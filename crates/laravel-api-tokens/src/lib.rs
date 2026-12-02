#![doc = include_str!("../README.md")]

mod abilities;
mod config;
mod error;
mod guard;
mod has_api_tokens;
mod owner;
mod plain_text;
mod provider;
mod prune;
mod token;

pub use self::abilities::{Abilities, AccessToken};
pub use self::config::ApiTokensConfig;
pub use self::error::ApiTokenError;
pub use self::guard::ApiTokens;
pub use self::has_api_tokens::{HasApiTokens, PendingToken};
pub use self::plain_text::PlainTextToken;
pub use self::provider::ApiTokensServiceProvider;
pub use self::token::{NewAccessToken, PersonalAccessToken};

/// The guides in `docs/`, whose examples compile as doctests.
#[cfg(doctest)]
mod guides {
    #[doc = include_str!("../docs/installation.md")]
    struct Installation;

    #[doc = include_str!("../docs/tokens.md")]
    struct Tokens;

    #[doc = include_str!("../docs/authentication.md")]
    struct Authentication;

    #[doc = include_str!("../docs/abilities.md")]
    struct Abilities;

    #[doc = include_str!("../docs/pruning.md")]
    struct Pruning;

    #[doc = include_str!("../docs/testing.md")]
    struct Testing;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn public_types_are_send_and_sync() {
        assert_send_sync::<AccessToken>();
        assert_send_sync::<Abilities>();
        assert_send_sync::<ApiTokenError>();
        assert_send_sync::<NewAccessToken>();
        assert_send_sync::<PendingToken>();
        assert_send_sync::<PlainTextToken>();
    }
}
