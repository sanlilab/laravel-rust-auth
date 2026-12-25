use std::fmt;
use std::marker::PhantomData;

use laravel::auth::RequestGuard;
use laravel::http::Request;
use laravel::model::update;

use crate::abilities::AccessToken;
use crate::has_api_tokens::HasApiTokens;
use crate::owner::key_from_text;
use crate::token::PersonalAccessToken;

/// The [`RequestGuard`] that authenticates requests by the API token in their
/// `Authorization: Bearer` header.
///
/// The framework resolves a request guard from the service container, so register one for each
/// user type that owns tokens, as [`ApiTokensServiceProvider`](crate::ApiTokensServiceProvider)
/// shows: `app.instance(ApiTokens::<User>::new())` in `with_services`. Then protect routes with
/// [`Authenticate::via`](laravel::auth::Authenticate::via):
///
/// ```no_run
/// # mod app {
/// # use laravel::auth::{Authenticatable, RememberToken};
/// # use laravel::hash::PasswordHash;
/// # use laravel::model::model;
/// # #[model]
/// # #[derive(Authenticatable)]
/// # pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
/// # impl laravel_api_tokens::HasApiTokens for User {
/// #     const TOKENABLE_TYPE: &'static str = "user";
/// #     async fn find_for_api_token(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
/// # }
/// # }
/// # use app::User;
/// use laravel::auth::Authenticate;
/// use laravel::prelude::*;
/// use laravel_api_tokens::ApiTokens;
///
/// pub fn routes(route: &mut Router) {
///     route.middleware(Authenticate::via::<ApiTokens<User>>()).group(|route| {
///         route.get("/me", async || "Hello");
///     });
/// }
/// ```
///
/// A token authenticates its owner while it exists and hasn't expired. Each use records the
/// token's `last_used_at`, and makes the token available to [`AccessToken::current`].
pub struct ApiTokens<U>(PhantomData<fn() -> U>);

impl<U> ApiTokens<U> {
    /// The guard for users of type `U`.
    #[must_use]
    pub fn new() -> Self {
        Self(PhantomData)
    }
}

impl<U> Default for ApiTokens<U> {
    fn default() -> Self {
        Self::new()
    }
}

impl<U> fmt::Debug for ApiTokens<U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ApiTokens<{}>", std::any::type_name::<U>())
    }
}

impl<U: HasApiTokens> RequestGuard for ApiTokens<U> {
    type User = U;

    async fn user(&self, request: &mut Request) -> laravel::Result<Option<U>> {
        let Some(plain_text) = request.bearer_token() else {
            return Ok(None);
        };
        let Some(mut token) = PersonalAccessToken::find_by_plain_text(plain_text).await? else {
            return Ok(None);
        };
        if token.tokenable_type != U::TOKENABLE_TYPE || token.is_expired() {
            return Ok(None);
        }
        let Some(owner) = key_from_text(&token.tokenable_id) else {
            return Ok(None);
        };
        let Some(user) = U::find_for_api_token(owner).await? else {
            return Ok(None);
        };

        update!(token {
            last_used_at: laravel::now()
        })
        .await?;
        AccessToken::from(&token).remember();

        Ok(Some(user))
    }
}
