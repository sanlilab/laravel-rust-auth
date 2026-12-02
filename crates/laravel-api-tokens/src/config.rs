use laravel::config::Section;

/// Settings for API tokens, read from the environment.
///
/// Override a field in `src/app.rs`:
///
/// ```no_run
/// use laravel::Application;
/// use laravel_api_tokens::ApiTokensConfig;
///
/// Application::configure().with_config(|config, _| {
///     config.section_mut::<ApiTokensConfig>().prefix = "acme_".to_owned();
/// });
/// ```
#[derive(Debug, Clone, Section)]
#[non_exhaustive]
pub struct ApiTokensConfig {
    /// Minutes until a new token expires, or `0` for tokens that never expire unless a
    /// token sets its own expiry.
    #[env("API_TOKENS_EXPIRATION", default = 0)]
    pub expiration_minutes: u64,

    /// Text put before every new token, such as `acme_`, so secret scanners can recognise
    /// leaked tokens.
    #[env("API_TOKENS_PREFIX", default = "")]
    pub prefix: String,
}
