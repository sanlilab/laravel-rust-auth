use std::fmt;
use std::marker::PhantomData;

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::guard::ApiTokens;
use crate::has_api_tokens::{HasApiTokens, default_expiry};

/// Registers API tokens for users of type `U`: the configuration, the `personal_access_tokens`
/// migration, and the [`ApiTokens`] guard.
///
/// Booting fails when `API_TOKENS_EXPIRATION` is too large to give a token an expiry date.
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
/// #     async fn find_token_owner(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
/// # }
/// # }
/// # use app::User;
/// use laravel::Application;
/// use laravel_api_tokens::ApiTokensServiceProvider;
///
/// Application::configure().with_providers(|providers| {
///     providers.add(ApiTokensServiceProvider::<User>::new());
/// });
/// ```
pub struct ApiTokensServiceProvider<U>(PhantomData<fn() -> U>);

impl<U> ApiTokensServiceProvider<U> {
    /// The provider for users of type `U`.
    #[must_use]
    pub fn new() -> Self {
        Self(PhantomData)
    }
}

impl<U> Default for ApiTokensServiceProvider<U> {
    fn default() -> Self {
        Self::new()
    }
}

impl<U> fmt::Debug for ApiTokensServiceProvider<U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ApiTokensServiceProvider<{}>", std::any::type_name::<U>())
    }
}

impl<U: HasApiTokens> ServiceProvider for ApiTokensServiceProvider<U> {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.instance(ApiTokens::<U>::new());
        app.migrations().add(laravel::db::migrations!("database/migrations"));
    }

    fn boot(&self, app: &Container) -> impl Future<Output = laravel::Result<()>> + Send {
        std::future::ready(default_expiry(app.config()).map(drop))
    }
}
