use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::config::PasskeysConfig;
use crate::error::PasskeyError;
use crate::relying_party::RelyingParty;

laravel::db::migrations!(fn migrations = "database/migrations");

/// Registers passkeys: the `PASSKEYS_*` configuration, the `passkeys` table's migration, and
/// the WebAuthn relying party.
///
/// Booting fails when the settings can't work, such as an origin that isn't a URL or a login
/// limit of zero.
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
        app.migrations().add(migrations());
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let passkeys = app.config().section::<PasskeysConfig>();
        let limits = [
            ("PASSKEYS_ATTEMPTS_PER_MINUTE", passkeys.attempts_per_minute),
            ("PASSKEYS_LOGIN_OPTIONS_PER_MINUTE", passkeys.login_options_per_minute),
        ];
        if let Some((name, _)) = limits.into_iter().find(|(_, limit)| *limit == 0) {
            return Err(PasskeyError::Configuration(
                format!("{name} is 0, so no passkey could ever log in: allow at least 1").into(),
            )
            .into());
        }
        app.resolve::<RelyingParty>().await?;

        Ok(())
    }
}
