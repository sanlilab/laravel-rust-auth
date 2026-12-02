use laravel::errors::Status;

/// Why a passkey ceremony failed.
#[derive(Debug, thiserror::Error, Status)]
#[non_exhaustive]
pub enum PasskeyError {
    /// The browser's answer didn't verify: a wrong signature, origin, or challenge, an unknown
    /// passkey, or a signature counter that didn't rise above the last one seen.
    #[error("the passkey could not be verified")]
    #[status(422)]
    Rejected(#[source] Option<Box<dyn std::error::Error + Send + Sync>>),

    /// There's no ceremony waiting for this session and user: it was never started, was already
    /// used, or expired. Ask for new options.
    #[error("there is no passkey ceremony in progress")]
    #[status(422)]
    NoCeremony,

    /// The passkey is already registered.
    #[error("the passkey is already registered")]
    #[status(409)]
    AlreadyRegistered,

    /// The relying party settings are invalid, such as an origin that isn't a URL.
    #[error("passkeys are misconfigured")]
    #[status(500)]
    Configuration(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl PasskeyError {
    pub(crate) fn rejected(cause: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Rejected(Some(Box::new(cause)))
    }
}
