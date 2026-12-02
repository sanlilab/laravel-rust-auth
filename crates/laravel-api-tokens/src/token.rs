use laravel::db;
use laravel::model::model;
use laravel::time::Timestamp;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::config::ApiTokensConfig;
use crate::plain_text::{self, PlainTextToken, Presented};

/// A personal access token, as the `personal_access_tokens` table stores it.
///
/// The `token` column holds the SHA-256 hash of the token's secret, never the secret itself.
///
/// ```no_run
/// # use laravel_api_tokens::PersonalAccessToken;
/// # async fn revoke(token: PersonalAccessToken) -> laravel::Result<()> {
/// if token.can("servers:delete") {
///     token.revoke().await?;
/// }
/// # Ok(())
/// # }
/// ```
#[model]
pub struct PersonalAccessToken {
    /// The token's key, which is also the part of the plain-text token before the `|`.
    pub id: i64,
    /// The type of user that owns the token, from [`HasApiTokens::TOKENABLE_TYPE`](crate::HasApiTokens::TOKENABLE_TYPE).
    pub tokenable_type: String,
    /// The key of the user that owns the token, as text.
    pub tokenable_id: String,
    /// A name the user chose, such as the device the token is for.
    pub name: String,
    #[serde(skip)]
    token: String,
    /// What the token may do. `*` allows everything.
    pub abilities: db::Json<Vec<String>>,
    /// When a request last authenticated with the token.
    pub last_used_at: Option<Timestamp>,
    /// When the token stops working, if ever.
    pub expires_at: Option<Timestamp>,
    /// When the token was created.
    pub created_at: Timestamp,
    /// When the token was last changed.
    pub updated_at: Timestamp,
}

/// A token that was just created, with its plain text.
#[derive(Debug)]
#[non_exhaustive]
#[must_use = "the plain-text token can't be read again, so hand it to the user"]
pub struct NewAccessToken {
    /// The stored token.
    pub token: PersonalAccessToken,
    /// The token in plain text. Show it to the user now: it can't be read again.
    pub plain_text: PlainTextToken,
}

impl PersonalAccessToken {
    /// Whether the token may perform the ability.
    #[must_use]
    pub fn can(&self, ability: &str) -> bool {
        allows(&self.abilities, ability)
    }

    /// Whether the token may not perform the ability.
    #[must_use]
    pub fn cant(&self, ability: &str) -> bool {
        !self.can(ability)
    }

    /// Whether the token has expired.
    #[must_use]
    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires_at| expires_at <= laravel::now().timestamp())
    }

    /// Revokes the token, so requests can't authenticate with it anymore.
    ///
    /// # Errors
    ///
    /// Fails when the token can't be deleted from the database.
    pub async fn revoke(self) -> laravel::Result<()> {
        self.delete().await
    }

    /// Finds the token that the plain text belongs to, if it exists and its secret matches.
    ///
    /// # Errors
    ///
    /// Fails when the database can't be queried.
    pub async fn find_by_plain_text(plain_text: &str) -> laravel::Result<Option<Self>> {
        let config = laravel::config();
        let Some(presented) = Presented::parse(plain_text, &config.section::<ApiTokensConfig>().prefix) else {
            return Ok(None);
        };
        let Some(token) = Self::find(presented.id).await? else {
            return Ok(None);
        };

        let hash = plain_text::hash(presented.secret);
        let matches: bool = hash.as_bytes().ct_eq(token.token.as_bytes()).into();

        Ok(matches.then_some(token))
    }

    pub(crate) async fn issue(
        tokenable_type: &str,
        tokenable_id: String,
        name: String,
        abilities: Vec<String>,
        expires_at: Option<Timestamp>,
    ) -> laravel::Result<NewAccessToken> {
        let secret = Zeroizing::new(laravel::str::random(40));

        let token = Self::create()
            .tokenable_type(tokenable_type)
            .tokenable_id(tokenable_id)
            .name(name)
            .token(plain_text::hash(&secret))
            .abilities(db::Json(abilities))
            .expires_at(expires_at)
            .await?;

        let config = laravel::config();
        let prefix = &config.section::<ApiTokensConfig>().prefix;
        let plain_text = PlainTextToken::new(format!("{prefix}{}|{}", token.id, secret.as_str()));

        Ok(NewAccessToken { token, plain_text })
    }
}

pub(crate) fn allows(abilities: &[String], ability: &str) -> bool {
    abilities.iter().any(|granted| granted == "*" || granted == ability)
}
