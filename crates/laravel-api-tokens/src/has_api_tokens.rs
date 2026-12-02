use std::pin::Pin;

use laravel::auth::Authenticatable;
use laravel::config::Config;
use laravel::time::{Span, Timestamp};

use crate::config::ApiTokensConfig;
use crate::owner::key_to_text;
use crate::token::{NewAccessToken, PersonalAccessToken};

/// A user who can own API tokens.
///
/// Implement it for your user model. `find_for_api_token` loads the user a token belongs to, so
/// it's also the place to keep some users out, such as suspended accounts:
///
/// ```no_run
/// # use laravel::auth::{Authenticatable, RememberToken};
/// # use laravel::hash::PasswordHash;
/// # use laravel::model::model;
/// # #[model]
/// # #[derive(Authenticatable)]
/// # pub struct User {
/// #     pub id: i64,
/// #     pub email: String,
/// #     #[serde(skip)]
/// #     pub password: PasswordHash,
/// #     #[serde(skip)]
/// #     pub remember_token: Option<RememberToken>,
/// # }
/// use laravel_api_tokens::HasApiTokens;
///
/// impl HasApiTokens for User {
///     const TOKENABLE_TYPE: &'static str = "user";
///
///     async fn find_for_api_token(id: i64) -> laravel::Result<Option<Self>> {
///         Self::find(id).await
///     }
/// }
/// ```
pub trait HasApiTokens: Authenticatable {
    /// The name stored with each token to tell apart the user types that own tokens, such as
    /// `"user"`. Give each type its own: an [`ApiTokens`](crate::ApiTokens) guard accepts only
    /// tokens stored with its type's name.
    const TOKENABLE_TYPE: &'static str;

    /// The user with the key, or `None` when the user doesn't exist or may not use tokens.
    ///
    /// # Errors
    ///
    /// Fails when the user can't be looked up.
    fn find_for_api_token(id: Self::Id) -> impl Future<Output = laravel::Result<Option<Self>>> + Send;

    /// Starts creating a token with a name and the abilities it may perform. Await it to store
    /// the token and get its plain text:
    ///
    /// ```no_run
    /// # use laravel_api_tokens::HasApiTokens;
    /// # use laravel::time::ToSpan;
    /// # async fn issue<U: HasApiTokens>(user: &U) -> laravel::Result<()> {
    /// let token = user
    ///     .create_token("ci", ["deploy"])
    ///     .expires_in(30.days())
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    fn create_token<A>(&self, name: impl Into<String>, abilities: A) -> PendingToken
    where
        A: IntoIterator<Item: Into<String>>,
    {
        PendingToken {
            tokenable_type: Self::TOKENABLE_TYPE,
            tokenable_id: key_to_text(&self.auth_id()),
            name: name.into(),
            abilities: abilities.into_iter().map(Into::into).collect(),
            expires_at: None,
        }
    }

    /// The user's tokens, newest first.
    ///
    /// # Errors
    ///
    /// Fails when the database can't be queried.
    fn tokens(&self) -> impl Future<Output = laravel::Result<Vec<PersonalAccessToken>>> + Send {
        let owner = key_to_text(&self.auth_id());

        async move {
            PersonalAccessToken::query()
                .filter(
                    PersonalAccessToken::tokenable_type.eq(Self::TOKENABLE_TYPE)
                        & PersonalAccessToken::tokenable_id.eq(owner?),
                )
                .order_by(PersonalAccessToken::id.desc())
                .get()
                .await
        }
    }

    /// Revokes one of the user's tokens by its key, such as from a settings page that lists
    /// [`tokens`](Self::tokens). A key that isn't one of the user's tokens is a `404`, so one
    /// user can't revoke another's token.
    ///
    /// # Errors
    ///
    /// Fails with a `404` when the user has no token with the key, and when the token can't be
    /// deleted.
    fn revoke_token(&self, id: i64) -> impl Future<Output = laravel::Result<()>> + Send {
        let owner = key_to_text(&self.auth_id());

        async move {
            let revoked = PersonalAccessToken::query()
                .filter(
                    PersonalAccessToken::id.eq(id)
                        & PersonalAccessToken::tokenable_type.eq(Self::TOKENABLE_TYPE)
                        & PersonalAccessToken::tokenable_id.eq(owner?),
                )
                .delete()
                .await?;

            if revoked == 0 {
                return Err(laravel::abort(404));
            }
            Ok(())
        }
    }

    /// Revokes every token the user owns, returning how many there were.
    ///
    /// # Errors
    ///
    /// Fails when the tokens can't be deleted.
    fn revoke_tokens(&self) -> impl Future<Output = laravel::Result<u64>> + Send {
        let owner = key_to_text(&self.auth_id());

        async move {
            PersonalAccessToken::query()
                .filter(
                    PersonalAccessToken::tokenable_type.eq(Self::TOKENABLE_TYPE)
                        & PersonalAccessToken::tokenable_id.eq(owner?),
                )
                .delete()
                .await
        }
    }
}

/// A token being created, from [`HasApiTokens::create_token`]. Await it to store the token.
#[must_use = "a token is only created once it's awaited"]
#[derive(Debug)]
pub struct PendingToken {
    tokenable_type: &'static str,
    tokenable_id: laravel::Result<String>,
    name: String,
    abilities: Vec<String>,
    expires_at: Option<Expiry>,
}

#[derive(Debug, Clone, Copy)]
enum Expiry {
    At(Timestamp),
    In(Span),
    Never,
}

impl PendingToken {
    /// Makes the token expire at a time, instead of after `API_TOKENS_EXPIRATION` minutes.
    pub fn expires_at(mut self, expires_at: Timestamp) -> Self {
        self.expires_at = Some(Expiry::At(expires_at));
        self
    }

    /// Makes the token expire after a span of time, such as `30.days()`.
    pub fn expires_in(mut self, span: Span) -> Self {
        self.expires_at = Some(Expiry::In(span));
        self
    }

    /// Makes the token never expire, even when `API_TOKENS_EXPIRATION` is set.
    pub fn never_expires(mut self) -> Self {
        self.expires_at = Some(Expiry::Never);
        self
    }

    async fn store(self) -> laravel::Result<NewAccessToken> {
        let expires_at = match self.expires_at {
            Some(Expiry::At(expires_at)) => Some(expires_at),
            Some(Expiry::In(span)) => Some(laravel::now().checked_add(span)?.timestamp()),
            Some(Expiry::Never) => None,
            None => default_expiry(&laravel::config())?,
        };

        PersonalAccessToken::issue(
            self.tokenable_type,
            self.tokenable_id?,
            self.name,
            self.abilities,
            expires_at,
        )
        .await
    }
}

/// When a token created now expires unless it sets its own expiry: `API_TOKENS_EXPIRATION`
/// minutes from now, or never when that's `0`.
pub(crate) fn default_expiry(config: &Config) -> laravel::Result<Option<Timestamp>> {
    let minutes = config.section::<ApiTokensConfig>().expiration_minutes;
    if minutes == 0 {
        return Ok(None);
    }

    minutes_from_now(minutes).map(Some).map_err(|error| {
        error.context(format!(
            "API_TOKENS_EXPIRATION is {minutes} minutes, which no expiry date can be"
        ))
    })
}

fn minutes_from_now(minutes: u64) -> laravel::Result<Timestamp> {
    let span = Span::new().try_minutes(i64::try_from(minutes)?)?;

    Ok(laravel::now().checked_add(span)?.timestamp())
}

impl IntoFuture for PendingToken {
    type Output = laravel::Result<NewAccessToken>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(self.store())
    }
}
