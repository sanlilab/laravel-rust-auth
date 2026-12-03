# Passkeys and Two-Factor Authentication

- [Introduction](#introduction)
- [Asking for the code after a passkey](#asking-for-the-code-after-a-passkey)
- [What the user sees](#what-the-user-sees)

<a name="introduction"></a>
## Introduction

A passkey is already two factors: something the user has, the device that holds the private key, and something they are or know, the biometric or PIN that the authenticator checks. The server requires that check through WebAuthn's user verification. So `handlers::login` skips the [`laravel-two-factor`](https://crates.io/crates/laravel-two-factor) challenge, even for users who turned on an authenticator app for their password logins.

An application that wants the code after every login asks for it after a passkey too, in its own login handler. `verify_login` returns the passkey's owner without logging them in, so the handler composes the two crates: verify the passkey, then start a challenge or log the user in. This crate doesn't depend on `laravel-two-factor`, and has no feature for it.

<a name="asking-for-the-code-after-a-passkey"></a>
## Asking for the code after a passkey

Your user type implements `TwoFactorAuthenticatable` from `laravel-two-factor` as well as `PasskeyUser`, and you register `TwoFactorServiceProvider` and your challenge route as that crate's guides describe. Then serve the passkey login with a handler of your own:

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
# impl laravel_two_factor::TwoFactorAuthenticatable for User {
#     const TWO_FACTOR_TYPE: &'static str = "user";
#     fn two_factor_account(&self) -> String { self.email.clone() }
#     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use laravel_passkeys::{LoginCredential, LoginResponse};
use laravel_two_factor as two_factor;

#[laravel::input]
#[validate(anyone)]
pub struct PasskeyLogin {
    credential: LoginCredential,
    #[serde(default)]
    remember: bool,
}

pub async fn passkey_login(
    auth: Auth<User>,
    session: Session,
    login: ValidRequest<PasskeyLogin>,
) -> laravel::Result<Json<LoginResponse>> {
    let user: User = laravel_passkeys::verify_login(&session, login.request(), &login.credential).await?;

    if two_factor::is_enabled(&user).await? {
        two_factor::challenge(&user).remember(login.remember).start(&session)?;

        return Ok(Json(LoginResponse::two_factor_challenge()));
    }
    auth.login(&user).remember(login.remember).await?;

    Ok(Json(LoginResponse::logged_in()))
}

pub fn routes(route: &mut Router) {
    route.post("/login/passkey/options", laravel_passkeys::handlers::login_options);
    route.post("/login/passkey", passkey_login);
    route.post("/two-factor-challenge", two_factor::handlers::login::<User>);
}
```

The handler takes the body the crate's own login handler takes, and answers the same `LoginResponse`, so the browser side doesn't change. The paths are your application's.

<a name="what-the-user-sees"></a>
## What the user sees

The passkey is verified exactly as for any login. Then, for a user who has confirmed two-factor authentication, the handler starts the challenge instead of logging them in, and answers:

```json
{ "two_factor": true }
```

The user is still a guest. The session holds the pending login, with the passkey login's `remember` choice, and your challenge route logs the user in once they enter a code or a recovery code, under `laravel-two-factor`'s limits. Starting the challenge regenerates the session ID. The browser code sends the user to your challenge page when `two_factor` is `true`, and on to your application otherwise:

```ts
window.location.assign(two_factor ? "/two-factor-challenge" : "/dashboard");
```

A user without two-factor authentication logs straight in, and the answer is `{ "two_factor": false }`. Different user types may log in through different handlers, so one can skip the challenge while another asks for it.
