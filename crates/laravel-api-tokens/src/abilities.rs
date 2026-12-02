use laravel::http::{Middleware, Next, Request, Response};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::error::ApiTokenError;
use crate::token::{PersonalAccessToken, allows};

const CURRENT: &str = "api_tokens.current";

/// The API token the current request authenticated with.
///
/// ```no_run
/// use laravel_api_tokens::AccessToken;
///
/// # fn check() {
/// if AccessToken::current().is_some_and(|token| token.can("servers:delete")) {
///     // ...
/// }
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AccessToken {
    /// The token's key.
    pub id: i64,
    /// The token's name.
    pub name: String,
    /// What the token may do.
    pub abilities: Vec<String>,
    /// When the token stops working, if ever.
    pub expires_at: Option<Timestamp>,
}

impl AccessToken {
    /// The token that authenticated the current request, or `None` when the request didn't
    /// authenticate with an API token, such as one using the session.
    #[must_use]
    pub fn current() -> Option<Self> {
        laravel::context::get_hidden(CURRENT)
    }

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

    pub(crate) fn remember(&self) {
        laravel::context::add_hidden(CURRENT, self);
    }
}

impl From<&PersonalAccessToken> for AccessToken {
    fn from(token: &PersonalAccessToken) -> Self {
        Self {
            id: token.id,
            name: token.name.clone(),
            abilities: token.abilities.0.clone(),
            expires_at: token.expires_at,
        }
    }
}

/// Middleware that lets a request through only when its API token has the abilities.
///
/// Requests without a token get a `401`, and tokens missing an ability get a `403`. Abilities
/// belong to tokens, so a request that the session authenticated gets the `401` too, unlike
/// with Sanctum, whose guard lets first-party session requests through with every ability. Put
/// it after [`Authenticate::via`](laravel::auth::Authenticate::via):
///
/// ```no_run
/// use laravel::prelude::*;
/// use laravel_api_tokens::Abilities;
///
/// pub fn routes(route: &mut Router) {
///     route.delete("/servers/{id}", async || "Deleted").middleware(Abilities::all(["servers:delete"]));
///     route.get("/servers", async || "Servers").middleware(Abilities::any(["servers:read", "servers:admin"]));
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Abilities {
    abilities: Vec<String>,
    every: bool,
}

impl Abilities {
    /// Requires the token to have every one of the abilities.
    #[must_use]
    pub fn all<A: IntoIterator<Item: Into<String>>>(abilities: A) -> Self {
        Self {
            abilities: abilities.into_iter().map(Into::into).collect(),
            every: true,
        }
    }

    /// Requires the token to have at least one of the abilities.
    #[must_use]
    pub fn any<A: IntoIterator<Item: Into<String>>>(abilities: A) -> Self {
        Self {
            abilities: abilities.into_iter().map(Into::into).collect(),
            every: false,
        }
    }

    fn check(&self, token: &AccessToken) -> Result<(), ApiTokenError> {
        let missing = self.abilities.iter().find(|ability| token.cant(ability));
        let allowed = if self.every {
            missing.is_none()
        } else {
            self.abilities.iter().any(|ability| token.can(ability))
        };
        if allowed {
            return Ok(());
        }

        let ability = missing.or(self.abilities.first()).cloned().unwrap_or_default();
        Err(ApiTokenError::MissingAbility(ability))
    }
}

impl Middleware for Abilities {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let token = AccessToken::current().ok_or(ApiTokenError::NoToken)?;
        self.check(&token)?;

        Ok(next.run(request).await)
    }
}
