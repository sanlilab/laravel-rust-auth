# Passkeys and Two-Factor Authentication

- [Introduction](#introduction)
- [Asking for the code after a passkey](#asking-for-the-code-after-a-passkey)
- [What changes](#what-changes)

<a name="introduction"></a>
## Introduction

A passkey is already two factors: something the user has, the device that holds the private key, and something they are or know, the biometric or PIN that the authenticator checks. The server requires that check through WebAuthn's user verification. So by default, a passkey login skips the [`laravel-two-factor`](https://crates.io/crates/laravel-two-factor) challenge, even for users who turned on an authenticator app for their password logins.

An application that wants the code after every login can ask for it after a passkey too.

<a name="asking-for-the-code-after-a-passkey"></a>
## Asking for the code after a passkey

Turn on the crate's `two-factor` feature:

```shell
cargo add laravel-passkeys --features two-factor
```

Your user type implements `TwoFactorAuthenticatable` from `laravel-two-factor` as well as `PasskeyUser`, and you register `TwoFactorServiceProvider` as that crate's guides describe. Then register the passkey routes with `passkeys_with_two_factor` instead of `passkeys`, next to the two-factor challenge route:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_passkeys::PasskeyUser for User {
#     const PASSKEY_TYPE: &'static str = "user";
#     fn passkey_username(&self) -> String { self.email.clone() }
#     async fn find_for_passkey(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# #[cfg(feature = "two-factor")]
# impl laravel_two_factor::TwoFactorAuthenticatable for User {
#     const TWO_FACTOR_TYPE: &'static str = "user";
#     fn two_factor_account(&self) -> String { self.email.clone() }
#     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
use laravel::prelude::*;
use laravel_passkeys::PasskeyRoutes;
# #[cfg(feature = "two-factor")]
use laravel_two_factor::handlers;

# #[cfg(feature = "two-factor")]
pub fn routes(route: &mut Router) {
    route.passkeys_with_two_factor::<User>();
    route.post("/two-factor-challenge", handlers::login::<User>);
}
```

`passkeys_with_two_factor` registers the same six routes, with `handlers::login_with_two_factor` behind `POST /passkeys/login`. It takes the same middleware as `passkeys`.

<a name="what-changes"></a>
## What changes

The passkey login verifies the passkey exactly as before. Then, for a user who has confirmed two-factor authentication, it starts the two-factor challenge instead of logging them in, and answers:

```json
{ "redirect": "/two-factor-challenge", "two_factor": true }
```

`redirect` is `PASSKEYS_TWO_FACTOR_REDIRECT`, `/two-factor-challenge` by default: point it at your challenge page. The user is still a guest. The session holds the pending login, with the passkey login's `remember` choice, and the challenge route logs the user in once they enter a code or a recovery code, under `laravel-two-factor`'s limits. Starting the challenge regenerates the session ID.

A user without two-factor authentication logs straight in, and the response is `{ "redirect": "/", "two_factor": false }`, as without the feature. The browser package's `loginWithPasskey` resolves to the response either way, so following `redirect` covers both.

Turning the feature on changes nothing until you register `passkeys_with_two_factor`. The routes from `passkeys` keep skipping the challenge, so you can offer both, such as for different user types.
