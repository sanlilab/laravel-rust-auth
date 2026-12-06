use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::has_api_tokens::default_expiry;

laravel::db::migrations!(fn migrations = "database/migrations");

/// Registers API tokens: the `API_TOKENS_*` configuration, the `personal_access_tokens`
/// migration, and the `api-tokens:prune-expired` command.
///
/// Every user type that owns tokens shares the table, so register the provider once and an
/// [`ApiTokens`](crate::ApiTokens) guard for each user type:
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
/// use laravel::Application;
/// use laravel_api_tokens::{ApiTokens, ApiTokensServiceProvider};
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(ApiTokensServiceProvider);
///     })
///     .with_services(|app| {
///         app.instance(ApiTokens::<User>::new());
///     });
/// ```
///
/// Booting fails when `API_TOKENS_EXPIRATION` is too large to give a token an expiry date.
#[derive(Debug, Clone, Copy, Default)]
pub struct ApiTokensServiceProvider;

impl ServiceProvider for ApiTokensServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
        app.discover(env!("CARGO_CRATE_NAME"));
    }

    fn boot(&self, app: &Container) -> impl Future<Output = laravel::Result<()>> + Send {
        std::future::ready(default_expiry(app.config()).map(drop))
    }
}
