use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

/// Registers two-factor authentication: the `TWO_FACTOR_*` configuration and the migrations
/// for the `two_factor_credentials` and `two_factor_recovery_codes` tables.
///
/// ```no_run
/// use laravel::Application;
/// use laravel_two_factor::TwoFactorServiceProvider;
///
/// Application::configure().with_providers(|providers| {
///     providers.add(TwoFactorServiceProvider);
/// });
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct TwoFactorServiceProvider;

impl ServiceProvider for TwoFactorServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.migrations().add(laravel::db::migrations!("database/migrations"));
    }
}
