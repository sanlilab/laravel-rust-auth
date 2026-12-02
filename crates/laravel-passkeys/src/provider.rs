use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::config::PasskeysConfig;
use crate::error::PasskeyError;
use crate::relying_party::RelyingParty;

/// Registers passkeys: the `PASSKEYS_*` configuration, the `passkeys` table's migration, and
/// the WebAuthn relying party.
///
/// Booting fails when the settings can't work, such as an origin that isn't a URL or a limit of
/// zero login attempts.
///
/// ```no_run
/// use laravel::Application;
/// use laravel_passkeys::PasskeysServiceProvider;
///
/// Application::configure().with_providers(|providers| {
///     providers.add(PasskeysServiceProvider);
/// });
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct PasskeysServiceProvider;

impl ServiceProvider for PasskeysServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(async |app| RelyingParty::from_config(app.config()));
        app.migrations().add(laravel::db::migrations!("database/migrations"));
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        if app.config().section::<PasskeysConfig>().attempts_per_minute == 0 {
            return Err(PasskeyError::Configuration(
                "PASSKEYS_ATTEMPTS_PER_MINUTE is 0, so no passkey could ever log in: allow at least 1".to_owned(),
            )
            .into());
        }
        app.resolve::<RelyingParty>().await?;

        Ok(())
    }
}
