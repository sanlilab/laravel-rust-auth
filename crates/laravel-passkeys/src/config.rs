use laravel::config::Section;

/// Settings for passkeys, read from the environment.
///
/// The relying party defaults to your `APP_URL`: its host is the relying party ID, and the URL
/// itself is the only origin allowed to use passkeys. Override a field in `src/app.rs`:
///
/// ```no_run
/// use laravel::Application;
/// use laravel_passkeys::PasskeysConfig;
///
/// Application::configure().with_config(|config, _| {
///     config.section_mut::<PasskeysConfig>().relying_party_name = Some("Acme".to_owned());
/// });
/// ```
#[derive(Debug, Clone, Section)]
#[non_exhaustive]
pub struct PasskeysConfig {
    /// The domain passkeys are bound to, such as `example.com`. Defaults to `APP_URL`'s host.
    #[env("PASSKEYS_RP_ID")]
    pub relying_party_id: Option<String>,

    /// The origin browsers must call from, such as `https://example.com`. Defaults to `APP_URL`.
    #[env("PASSKEYS_ORIGIN")]
    pub origin: Option<String>,

    /// The name browsers show while asking for a passkey. Defaults to `APP_NAME`.
    #[env("PASSKEYS_RP_NAME")]
    pub relying_party_name: Option<String>,

    /// Passkey logins each client may attempt per minute. A successful login starts the count
    /// over.
    #[env("PASSKEYS_ATTEMPTS_PER_MINUTE", default = 10)]
    pub attempts_per_minute: u32,

    /// Passkey logins each client may start per minute, by asking for login options.
    #[env("PASSKEYS_LOGIN_OPTIONS_PER_MINUTE", default = 30)]
    pub login_options_per_minute: u32,

    /// Where the login response tells the browser to go after a passkey login.
    #[env("PASSKEYS_REDIRECT", default = "/")]
    pub redirect: String,

    /// Where the login response sends users who still owe a two-factor code, with the routes
    /// that `passkeys_with_two_factor` registers under the `two-factor` feature.
    #[env("PASSKEYS_TWO_FACTOR_REDIRECT", default = "/two-factor-challenge")]
    pub two_factor_redirect: String,
}
