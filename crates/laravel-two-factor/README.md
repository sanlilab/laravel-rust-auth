# laravel-two-factor

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

TOTP two-factor authentication with recovery codes for [Laravel for Rust](https://github.com/laravel/rust-framework), built on [`totp-rs`](https://crates.io/crates/totp-rs), like Laravel Fortify's two-factor authentication.

Users scan a QR code with an authenticator app and confirm it with their first code. From then on, logging in takes their password and a six-digit code, or one of their single-use recovery codes. Secrets are encrypted with the application's `APP_KEY`, recovery codes are stored only as SHA-256 hashes, each code works once, and wrong answers are rate limited per user.

## Installation

```shell
cargo add laravel-two-factor
```

Implement `TwoFactorAuthenticatable` for your user and register the provider in `src/app.rs`:

```rust,no_run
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
use laravel::Application;
use laravel_two_factor::TwoFactorServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(TwoFactorServiceProvider);
});
```

Then run `laravel migrate` to create the `two_factor_credentials` and `two_factor_recovery_codes` tables.

## Example

The crate is a set of functions your handlers call, and it registers no routes. A settings page turns it on with `enable` and `confirm`. Your login handler checks the password and, for a user with two-factor authentication, starts a challenge instead of logging them in. Your challenge route takes the code, here through the crate's optional handler, `handlers::login`, which calls `pass_challenge`. The paths are your application's choice:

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
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel_two_factor::{self as two_factor, handlers};

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
}

pub async fn login(auth: Auth<User>, session: Session, Valid(form): Valid<Login>) -> laravel::Result<Redirect> {
    let Some(user) = auth.validate(&form.email, &form.password).await? else {
        invalid!(email => "These credentials do not match our records.");
    };

    if two_factor::is_enabled(&user).await? {
        two_factor::challenge(&user).start(&session)?;

        return Ok(Redirect::to("/two-factor-challenge"));
    }

    auth.login(&user).await?;

    Ok(Redirect::to("/dashboard"))
}

pub fn routes(route: &mut Router) {
    route.post("/login", login);
    // Takes a `code` or a `recovery_code`, and logs the user in.
    route.post("/two-factor-challenge", handlers::login::<User>);
}
```

## Documentation

The guides cover every option, error, and limit. They ship inside the crate, in its `docs/` directory, so the copy in your Cargo registry matches the version in your `Cargo.lock`.

- [Installation](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-two-factor/docs/installation.md): your user type, the tables, the encryption key, and the cache store.
- [Configuration and Limits](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-two-factor/docs/configuration.md): the `TWO_FACTOR_*` variables, boot checks, the time window, and the rate limits.
- [Enabling and Confirming](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-two-factor/docs/enabling.md): the settings page, what is stored, turning it off, the `Required` middleware, and errors.
- [The Login Challenge](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-two-factor/docs/challenge.md): starting a challenge, passing it in your challenge route, failed answers, and the optional handler.
- [Recovery Codes](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-two-factor/docs/recovery-codes.md): what they are, how they're stored, using, counting, and regenerating them.
- [Testing](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-two-factor/docs/testing.md): generating codes in tests, the challenge, recovery codes, and throttling.

Passkeys from [`laravel-passkeys`](https://crates.io/crates/laravel-passkeys) skip this challenge with that crate's login handler. A passkey login handler of your own can ask for the code too, with `laravel_passkeys::verify_login`, `two_factor::is_enabled` and `two_factor::challenge`.

## Agent skill

The crate also ships an [Agent Skill](https://agentskills.io) that points coding agents at the guides for your installed version and lists the rules they most often get wrong. Install it into your application with:

```shell
npx skills add sanlilab/laravel-rust-auth --skill laravel-two-factor
```

## License

MIT
