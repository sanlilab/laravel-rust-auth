# Enabling and Confirming

- [Introduction](#introduction)
- [Starting the setup](#starting-the-setup)
    - [What the setup holds](#what-the-setup-holds)
    - [What is stored](#what-is-stored)
- [Confirming the app](#confirming-the-app)
- [Turning it off](#turning-it-off)
- [Requiring two-factor authentication](#requiring-two-factor-authentication)
- [Errors](#errors)

<a name="introduction"></a>
## Introduction

A user turns on two-factor authentication in two steps, from a settings page where they're logged in:

1. `two_factor::enable(&user)` creates a secret and recovery codes, and returns the QR code for the user to scan.
2. `two_factor::confirm(&user, code)` checks the first code from the app. Only then is two-factor authentication on, so a user who scanned nothing, or scanned it wrong, isn't locked out.

`two_factor::is_enabled(&user)` tells you whether the user has confirmed, and `two_factor::disable(&user)` turns it off again.

The examples on this page are handlers for that settings page, under `/user/two-factor`. They use a `User` model that implements `TwoFactorAuthenticatable`, as [Installation](installation.md#your-user-type) shows, and import the crate as `two_factor`.

<a name="starting-the-setup"></a>
## Starting the setup

Ask for the user's password, then call `enable` and show what it returns:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_two_factor::TwoFactorAuthenticatable for User {
#     const TWO_FACTOR_TYPE: &'static str = "user";
#     fn two_factor_account(&self) -> String { self.email.clone() }
#     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel_two_factor as two_factor;

#[laravel::input]
#[validate(authenticated)]
pub struct PasswordCheck {
    #[validate(required, current_password)]
    password: Password,
}

pub async fn enable(
    Authenticated(user): Authenticated<User>,
    Valid(_form): Valid<PasswordCheck>,
) -> laravel::Result<Json<serde_json::Value>> {
    let setup = two_factor::enable(&user).await?;
    let recovery_codes: Vec<&str> = setup.recovery_codes().iter().map(|code| code.as_str()).collect();

    Ok(Json(serde_json::json!({
        "qr_code_svg": setup.qr_code_svg(),
        "setup_key": setup.setup_key().as_str(),
        "recovery_codes": recovery_codes,
    })))
}
```

Render `qr_code_svg` as markup, show `setup_key` for users who type the secret into their app instead of scanning, and ask the user to save the recovery codes. The next request can't read any of them again.

Calling `enable` again before the user confirms starts over: it replaces the unconfirmed secret and its recovery codes with new ones, and the old QR code stops working. Once the user has confirmed, `enable` fails with `TwoFactorError::AlreadyEnabled` (`409`) and changes nothing, even when a confirmation lands at the same moment. To start over with a new app, [turn it off](#turning-it-off) first.

`enable` fails with `TwoFactorError::InvalidAccountName` (`422`) when the user's `two_factor_account` contains `:`, and stores nothing.

<a name="what-the-setup-holds"></a>
### What the setup holds

`enable` returns a `Setup`:

| Method | Returns |
| --- | --- |
| `qr_code_svg()` | An SVG QR code, at least 192 by 192 pixels, black on white. It encodes the `otpauth://totp/...` URL with the secret, the issuer, and the user's account name |
| `setup_key()` | The secret in base32, 32 characters, as a `SetupKey`. `as_str()` reads it |
| `recovery_codes()` | The new [recovery codes](recovery-codes.md), as `RecoveryCode`s. `as_str()` reads each one |

Both the QR code and the setup key hold the secret, so anyone who sees them can generate the user's codes. Show them only to the user, in the response to the request that called `enable`. Never log them, put them in the session, or send them by email.

The crate keeps them from leaking where it can. `Setup` and every value in it wipe their memory when dropped, and their `Debug` output is redacted: formatting a `Setup` with `{:?}` prints the number of recovery codes and nothing secret. `Setup` is `#[must_use]`, so dropping it unread is a compiler warning.

<a name="what-is-stored"></a>
### What is stored

`enable` writes one row to `two_factor_credentials` and the recovery codes to `two_factor_recovery_codes`, in one transaction:

- The secret is 160 random bits, encrypted with your `APP_KEY` by the framework's `Encrypted<String>`. A copy of the database alone doesn't reveal it.
- Each recovery code is stored as its SHA-256 hash, never as text.
- `confirmed_at` stays empty until the user confirms.

<a name="confirming-the-app"></a>
## Confirming the app

Once the user has scanned the QR code, they type the code their app shows, and you pass it to `confirm`:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_two_factor::TwoFactorAuthenticatable for User {
#     const TWO_FACTOR_TYPE: &'static str = "user";
#     fn two_factor_account(&self) -> String { self.email.clone() }
#     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
use laravel::prelude::*;
use laravel_two_factor as two_factor;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmApp {
    #[validate(required)]
    code: String,
}

pub async fn confirm(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ConfirmApp>,
) -> laravel::Result<Redirect> {
    two_factor::confirm(&user, &form.code).await?;

    Ok(Redirect::back().with("status", "Two-factor authentication is on."))
}
```

`confirm` checks the code as the [login challenge](challenge.md) does, with the same [time window](configuration.md#codes-and-time), and records its time step as used. It fails:

- With a validation error on the `code` field, "The provided two-factor authentication code was invalid.", for a wrong, expired, or already used code. A browser goes back to the form with the message next to the field, and a JSON client gets a `422`.
- With a `429` and the framework's `TooManyAttempts` error when the user has used up their [attempts](configuration.md#rate-limits).
- With `TwoFactorError::NotEnabled` (`409`) when the user never called `enable`, or when a newer `enable` replaced the secret meanwhile. Show the setup again.
- With `TwoFactorError::AlreadyEnabled` (`409`) when the user has already confirmed.

<a name="turning-it-off"></a>
## Turning it off

`disable` deletes the user's secret and recovery codes, so their next login asks only for the password. Ask for the password first, so someone at an unlocked computer can't turn it off:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_two_factor::TwoFactorAuthenticatable for User {
#     const TWO_FACTOR_TYPE: &'static str = "user";
#     fn two_factor_account(&self) -> String { self.email.clone() }
#     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
# #[laravel::input]
# #[validate(authenticated)]
# pub struct PasswordCheck {
#     #[validate(required, current_password)]
#     password: laravel::hash::Password,
# }
# async fn enable() {}
# async fn confirm() {}
use laravel::auth::Authenticate;
use laravel::prelude::*;
use laravel_two_factor as two_factor;

pub async fn disable(
    Authenticated(user): Authenticated<User>,
    Valid(_form): Valid<PasswordCheck>,
) -> laravel::Result<Redirect> {
    two_factor::disable(&user).await?;

    Ok(Redirect::back().with("status", "Two-factor authentication is off."))
}

pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.post("/user/two-factor", enable);
        route.post("/user/two-factor/confirm", confirm);
        route.delete("/user/two-factor", disable);
    });
}
```

`disable` succeeds when there's nothing to turn off, so a repeated request is harmless. It doesn't touch the user's sessions: devices that are logged in stay logged in.

To show the right buttons on the settings page, call `two_factor::is_enabled(&user)`. It's `true` only once the user has confirmed.

<a name="requiring-two-factor-authentication"></a>
## Requiring two-factor authentication

The `Required` middleware lets only users who have confirmed two-factor authentication through, such as on an admin area. Put it after `Authenticate`:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_two_factor::TwoFactorAuthenticatable for User {
#     const TWO_FACTOR_TYPE: &'static str = "user";
#     fn two_factor_account(&self) -> String { self.email.clone() }
#     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
use laravel::auth::Authenticate;
use laravel::prelude::*;
use laravel_two_factor as two_factor;

pub fn routes(route: &mut Router) {
    let required = two_factor::Required::<User>::new().redirect_to("/settings/security");

    route.middleware((Authenticate, required)).group(|route| {
        route.get("/admin", async || "Admin");
    });
}
```

Other users get a `403` with `TwoFactorError::Required`. With `redirect_to`, a browser goes to your setup page instead, and a request that expects JSON still gets the `403`.

`Required` checks that the user has two-factor authentication turned on. It doesn't check how the current session logged in: a session that a passkey started, through `laravel-passkeys` without its `two-factor` feature, passes too.

<a name="errors"></a>
## Errors

Wrong codes aren't errors of this crate: they fail validation on the `code` or `recovery_code` field. Everything else is a `TwoFactorError`:

| Variant | Status | When |
| --- | --- | --- |
| `AlreadyEnabled` | `409` | `enable` or `confirm` for a user who has already confirmed |
| `NotEnabled` | `409` | `confirm` without an unconfirmed secret, `regenerate_recovery_codes` without any secret, or a challenge for a user whose two-factor authentication was turned off after the challenge started |
| `Required` | `403` | `Required` refused a user without two-factor authentication |
| `NoPendingLogin` | `401` | An answer to the challenge without a [pending login](challenge.md#starting-a-challenge) in the session, or for a user `find_for_two_factor` no longer returns |
| `InvalidAccountName` | `422` | `enable` for a user whose account name contains `:` |
| `Configuration(source)` | `500` | A [setting](configuration.md#checks-at-boot) can't work. The application doesn't boot |
| `Setup(source)` | `500` | The secret or its QR code couldn't be built |

The framework renders each one as JSON for a request that expects JSON, and as an error page for a browser. To find one in a `laravel::Error`, use `error.downcast_ref::<TwoFactorError>()`. `TwoFactorError` is `#[non_exhaustive]`, so a `match` on it needs a `_` arm.
