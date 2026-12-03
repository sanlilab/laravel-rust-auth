# Installation

- [Introduction](#introduction)
- [Installation](#installation)
    - [Your user type](#your-user-type)
    - [Registering the provider](#registering-the-provider)
    - [Running the migrations](#running-the-migrations)
- [What your application builds](#what-your-application-builds)
- [Before you deploy](#before-you-deploy)
    - [The encryption key](#the-encryption-key)
    - [The cache store](#the-cache-store)
- [Cargo features](#cargo-features)

<a name="introduction"></a>
## Introduction

`laravel-two-factor` adds time-based one-time passwords (TOTP, RFC 6238) to your password logins, the way Laravel Fortify's two-factor authentication does in PHP. A user scans a QR code with an authenticator app, such as Google Authenticator, 1Password, or Authy, and confirms it with the first six-digit code. From then on, logging in takes their password and a code from the app, or one of their single-use [recovery codes](recovery-codes.md).

The crate stores the authenticator secret encrypted with your application's `APP_KEY`, and stores only SHA-256 hashes of recovery codes. Each code works once, and wrong answers are rate limited per user. The codes come from the [`totp-rs`](https://crates.io/crates/totp-rs) crate: SHA-1, six digits, 30-second steps, which every authenticator app supports.

The crate plugs into the framework's session authentication. Read the framework's `authentication.md` and `session.md` guides first.

<a name="installation"></a>
## Installation

Add the crate to your application:

```shell
cargo add laravel-two-factor
```

Then implement `TwoFactorAuthenticatable` for your user model, register the service provider, and run the migrations.

<a name="your-user-type"></a>
### Your user type

`TwoFactorAuthenticatable` extends the framework's `Authenticatable`:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User {
#     pub id: i64,
#     pub email: String,
#     #[serde(skip)]
#     pub password: PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<RememberToken>,
# }
use laravel_two_factor::TwoFactorAuthenticatable;

impl TwoFactorAuthenticatable for User {
    const TWO_FACTOR_TYPE: &'static str = "user";

    fn two_factor_account(&self) -> String {
        self.email.clone()
    }

    async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> {
        Self::find(id).await
    }
}
# }
```

- `TWO_FACTOR_TYPE` is stored with each user's secret to tell apart the user types that use two-factor authentication. Give each type its own name. Two types with the same name and a user with the same key in each would share one secret, so a code from one user's app would pass the other's challenge. The trait gives the constant no default.
- `two_factor_account` is the account name the authenticator app shows under the issuer, such as an email address. It can't contain `:`, which the `otpauth://` URL uses to separate it from the issuer: [`enable`](enabling.md#starting-the-setup) fails with `TwoFactorError::InvalidAccountName` for such a name. The name only labels the entry in the app. Codes don't depend on it, so a user whose email changes keeps a working app.
- `find_for_two_factor` loads the user whose login waits for a code. Return `None` for a user who may no longer log in, such as a suspended account. The challenge then fails with `TwoFactorError::NoPendingLogin`.

The user's key may be an integer, a UUID, a ULID, or a string. The tables store it as text.

<a name="registering-the-provider"></a>
### Registering the provider

Register `TwoFactorServiceProvider` in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_two_factor::TwoFactorServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(TwoFactorServiceProvider);
});
```

The provider registers the [configuration](configuration.md) and the migrations, and [checks the settings](configuration.md#checks-at-boot) when the application boots. It registers no routes: every route is your application's, at the paths you choose, as [The Login Challenge](challenge.md#the-challenge-route) shows.

<a name="running-the-migrations"></a>
### Running the migrations

Once the provider is registered, run the migrations:

```shell
laravel migrate
```

They create two tables. `two_factor_credentials` holds one row per user who has started enabling two-factor authentication:

| Column | Holds |
| --- | --- |
| `authenticatable_type`, `authenticatable_id` | The user's `TWO_FACTOR_TYPE` and key. Unique together |
| `secret` | The base32 secret, encrypted with `APP_KEY` |
| `confirmed_at` | When the user confirmed their app, or `NULL` while they haven't |
| `last_used_step` | The 30-second step of the last code accepted, so no code works twice |

`two_factor_recovery_codes` holds one row per recovery code: the credential it belongs to, the SHA-256 hash of the code, and `used_at`. Deleting a credential deletes its recovery codes through the foreign key.

<a name="what-your-application-builds"></a>
## What your application builds

The crate gives you functions, an optional handler for the challenge, and a middleware. The routes and the pages are yours:

1. A settings section where the user turns two-factor authentication on and off: it calls [`enable`, `confirm`, and `disable`](enabling.md).
2. Your login handler, which checks the password and, for a user with two-factor authentication, [starts a challenge](challenge.md#starting-a-challenge) instead of logging them in.
3. A challenge page with a form for the code or a recovery code, and the [challenge route](challenge.md#the-challenge-route) it posts to.
4. A way to show and regenerate [recovery codes](recovery-codes.md).

Optionally, the [`Required` middleware](enabling.md#requiring-two-factor-authentication) keeps users without two-factor authentication out of some routes. A passkey login from `laravel-passkeys` can ask for the code too, as that crate's two-factor guide shows.

<a name="before-you-deploy"></a>
## Before you deploy

<a name="the-encryption-key"></a>
### The encryption key

The secrets are encrypted with `APP_KEY`, so the key must stay the same as long as the secrets exist. When you rotate it, list the old key in `APP_PREVIOUS_KEYS`, as the framework's `encryption.md` guide describes. A secret that no key decrypts can't be loaded. Every function that reads the user's credential, `is_enabled` and `disable` included, then fails with an error that names the `secret` column, so the login handler can't log that user in at all, not even with a recovery code, until you delete their row from `two_factor_credentials`.

<a name="the-cache-store"></a>
### The cache store

The [rate limit](configuration.md#rate-limits) on answers keeps its counters in the default cache store. The framework's `memory` store, the default when `CACHE_STORE` isn't set, keeps a separate count in each process, so an application that runs on more than one server or process allows that many more guesses. Set `CACHE_STORE` to `database` or `redis` in production.

<a name="cargo-features"></a>
## Cargo features

An application needs none of these: its own `laravel-rust` database driver feature is enough. They exist so the crate builds on its own, because `laravel-rust` 0.1 doesn't compile with its `database` feature unless a driver is enabled too.

| Feature | Enables |
| --- | --- |
| `database-sqlite` | `laravel-rust/database-sqlite` |
| `database-postgres` | `laravel-rust/database-postgres` |
| `database-mysql` | `laravel-rust/database-mysql` |
