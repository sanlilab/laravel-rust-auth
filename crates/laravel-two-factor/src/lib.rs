#![doc = include_str!("../README.md")]

mod challenge;
mod config;
mod credential;
mod error;
pub mod handlers;
mod provider;
mod qr;
mod required;
mod routes;
mod secret;
mod setup;
mod totp;
mod user;

pub use self::challenge::{Challenge, ChallengeAnswer, challenge, has_pending_challenge, pass_challenge};
pub use self::config::TwoFactorConfig;
pub use self::error::TwoFactorError;
pub use self::provider::TwoFactorServiceProvider;
pub use self::required::Required;
pub use self::routes::{PendingTwoFactorRoutes, TwoFactorRoutes};
pub use self::secret::{RecoveryCode, SetupKey};
pub use self::setup::{
    Setup, confirm, disable, enable, is_enabled, regenerate_recovery_codes, remaining_recovery_codes,
};
pub use self::user::TwoFactorAuthenticatable;

/// The guides in `docs/`, whose examples compile as doctests.
#[cfg(doctest)]
mod guides {
    #[doc = include_str!("../docs/installation.md")]
    struct Installation;

    #[doc = include_str!("../docs/configuration.md")]
    struct Configuration;

    #[doc = include_str!("../docs/enabling.md")]
    struct Enabling;

    #[doc = include_str!("../docs/challenge.md")]
    struct Challenge;

    #[doc = include_str!("../docs/recovery-codes.md")]
    struct RecoveryCodes;

    #[doc = include_str!("../docs/testing.md")]
    struct Testing;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn public_types_are_send_and_sync() {
        assert_send_sync::<Challenge>();
        assert_send_sync::<ChallengeAnswer>();
        assert_send_sync::<RecoveryCode>();
        assert_send_sync::<Setup>();
        assert_send_sync::<SetupKey>();
        assert_send_sync::<TwoFactorError>();
    }
}
