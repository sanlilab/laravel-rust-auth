use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::config::TwoFactorConfig;
use crate::error::TwoFactorError;
use crate::totp;

laravel::db::migrations!(fn migrations = "database/migrations");

/// Registers two-factor authentication: the `TWO_FACTOR_*` configuration and the migrations
/// for the `two_factor_credentials` and `two_factor_recovery_codes` tables.
///
/// Booting fails when the settings can't work, such as an issuer that contains `:`.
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
        app.migrations().add(migrations());
    }

    fn boot(&self, app: &Container) -> impl Future<Output = laravel::Result<()>> + Send {
        std::future::ready(check_settings(app.config()))
    }
}

fn check_settings(config: &Config) -> laravel::Result<()> {
    if config.section::<TwoFactorConfig>().attempts_per_minute == 0 {
        return Err(misconfigured(
            "TWO_FACTOR_ATTEMPTS_PER_MINUTE is 0, so no code could ever be checked: allow at least 1".to_owned(),
        ));
    }
    let issuer = totp::issuer(config);
    if issuer.contains(':') {
        return Err(misconfigured(format!(
            "the issuer `{issuer}` contains `:`, which the `otpauth://` URL can't hold: set \
             TWO_FACTOR_ISSUER to a name without it"
        )));
    }

    Ok(())
}

fn misconfigured(reason: String) -> laravel::Error {
    TwoFactorError::Configuration(reason.into()).into()
}
