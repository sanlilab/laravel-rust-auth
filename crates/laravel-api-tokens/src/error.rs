use laravel::errors::Status;

/// Why a request can't use its API token.
#[derive(Debug, thiserror::Error, Status)]
#[non_exhaustive]
pub enum ApiTokenError {
    /// The route needs an ability the token wasn't given.
    #[error("the token is missing the `{0}` ability")]
    #[status(403)]
    MissingAbility(String),

    /// The route checks abilities, but the request wasn't authenticated with an API token.
    #[error("the request has no API token")]
    #[status(401)]
    NoToken,
}
