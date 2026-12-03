#![doc = include_str!("../README.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]

mod ceremony;
mod config;
mod credential;
mod error;
pub mod handlers;
mod login;
mod provider;
mod registration;
mod relying_party;
mod routes;
mod user;

pub use self::config::PasskeysConfig;
pub use self::credential::RegisteredPasskey;
pub use self::error::PasskeyError;
pub use self::login::{LoginCredential, LoginOptions, LoginResponse, login_options, verify_login};
pub use self::provider::PasskeysServiceProvider;
pub use self::registration::{
    RegistrationCredential, RegistrationOptions, delete, passkeys, register, registration_options,
};
pub use self::routes::{PasskeyRoutes, PendingPasskeyRoutes};
pub use self::user::PasskeyUser;

/// The guides in `docs/`, whose examples compile as doctests.
#[cfg(doctest)]
mod guides {
    #[doc = include_str!("../docs/installation.md")]
    struct Installation;

    #[doc = include_str!("../docs/registering.md")]
    struct Registering;

    #[doc = include_str!("../docs/login.md")]
    struct Login;

    #[doc = include_str!("../docs/managing.md")]
    struct Managing;

    #[doc = include_str!("../docs/javascript.md")]
    struct Javascript;

    #[doc = include_str!("../docs/two-factor.md")]
    struct TwoFactor;

    #[doc = include_str!("../docs/security.md")]
    struct Security;

    #[doc = include_str!("../docs/testing.md")]
    struct Testing;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn public_types_are_send_and_sync() {
        assert_send_sync::<LoginCredential>();
        assert_send_sync::<LoginOptions>();
        assert_send_sync::<LoginResponse>();
        assert_send_sync::<RegistrationCredential>();
        assert_send_sync::<RegistrationOptions>();
        assert_send_sync::<PasskeyError>();
        assert_send_sync::<RegisteredPasskey>();
    }
}
