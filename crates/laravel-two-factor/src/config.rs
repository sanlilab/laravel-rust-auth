use laravel::config::Section;

/// Settings for two-factor authentication, read from the environment.
///
/// Override a field in `src/app.rs`:
///
/// ```no_run
/// use laravel::Application;
/// use laravel_two_factor::TwoFactorConfig;
///
/// Application::configure().with_config(|config, _| {
///     config.section_mut::<TwoFactorConfig>().issuer = Some("Acme".to_owned());
/// });
/// ```
#[derive(Debug, Clone, Section)]
#[non_exhaustive]
pub struct TwoFactorConfig {
    /// The name authenticator apps show next to the account. Defaults to the app's name. It can't
    /// contain `:`: the application doesn't boot when it does.
    #[env("TWO_FACTOR_ISSUER")]
    pub issuer: Option<String>,

    /// How many recovery codes a user gets.
    #[env("TWO_FACTOR_RECOVERY_CODES", default = 8)]
    pub recovery_codes: usize,

    /// How many 30-second steps a code may be early or late, to allow for clock drift.
    #[env("TWO_FACTOR_WINDOW", default = 1)]
    pub window: u16,

    /// Answers a pending login, or a user confirming their app, may submit per minute before
    /// they're throttled. A correct answer starts the count over.
    #[env("TWO_FACTOR_ATTEMPTS_PER_MINUTE", default = 5)]
    pub attempts_per_minute: u32,

    /// Where [`handlers::login`](crate::handlers::login) sends a browser after the user passes the
    /// challenge, such as your dashboard. A page of the application, as Fortify's `home` is.
    #[env("TWO_FACTOR_REDIRECT", default = "/")]
    pub redirect: String,
}
