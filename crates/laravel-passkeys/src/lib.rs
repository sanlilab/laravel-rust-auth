#![doc = include_str!("../README.md")]

mod body;
mod ceremony;
mod config;
mod credential;
mod error;
mod login;
mod provider;
mod registration;
mod relying_party;
mod routes;
mod user;

pub use self::config::PasskeysConfig;
pub use self::credential::RegisteredPasskey;
pub use self::error::PasskeyError;
pub use self::login::{LoginResponse, login, login_options, login_with_two_factor};
pub use self::provider::PasskeysServiceProvider;
pub use self::registration::{delete, destroy, index, passkeys, registration_options, store};
pub use self::routes::PasskeyRoutes;
pub use self::user::PasskeyUser;

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn public_types_are_send_and_sync() {
        assert_send_sync::<LoginResponse>();
        assert_send_sync::<PasskeyError>();
        assert_send_sync::<RegisteredPasskey>();
    }
}
