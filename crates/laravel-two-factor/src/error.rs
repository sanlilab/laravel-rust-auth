use laravel::errors::Status;

/// Why a two-factor operation can't go ahead.
///
/// Wrong codes aren't errors of this type: they fail validation on the `code` or
/// `recovery_code` field, so forms show the message next to the field.
#[derive(Debug, thiserror::Error, Status)]
#[non_exhaustive]
pub enum TwoFactorError {
    /// The user already has confirmed two-factor authentication. Disable it first to start over.
    #[error("two-factor authentication is already enabled")]
    #[status(409)]
    AlreadyEnabled,

    /// The user has no unconfirmed secret to use: they haven't started enabling two-factor
    /// authentication, or a newer call to `enable` replaced the secret being confirmed.
    #[error("two-factor authentication is not enabled")]
    #[status(409)]
    NotEnabled,

    /// The route needs a user with two-factor authentication enabled.
    #[error("two-factor authentication is required")]
    #[status(403)]
    Required,

    /// There's no login waiting for a two-factor challenge in this session. A pending login
    /// lasts until the user passes the challenge or the session ends.
    #[error("there is no pending two-factor login")]
    #[status(401)]
    NoPendingLogin,

    /// The user's [account name](crate::TwoFactorAuthenticatable::two_factor_account) contains
    /// `:`, which the `otpauth://` URL authenticator apps scan can't hold.
    #[error("the two-factor account name contains `:`")]
    #[status(422)]
    InvalidAccountName,

    /// The settings can't work, such as an issuer that contains `:`. The application doesn't boot.
    #[error("two-factor authentication is misconfigured")]
    #[status(500)]
    Configuration(#[source] Box<dyn std::error::Error + Send + Sync>),

    /// The authenticator secret or its QR code couldn't be built.
    #[error("the authenticator could not be set up")]
    #[status(500)]
    Setup(#[source] Box<dyn std::error::Error + Send + Sync>),
}
