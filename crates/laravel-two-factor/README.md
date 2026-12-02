# laravel-two-factor

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

TOTP two-factor authentication with recovery codes for
[Laravel for Rust](https://github.com/laravel/rust-framework), built on
[`totp-rs`](https://docs.rs/totp-rs).

Users scan a QR code with an authenticator app and confirm it with their first code. From then on,
logging in takes their password and a six-digit code, or one of their single-use recovery codes.
Secrets are encrypted with the application's encrypter, recovery codes are stored only as SHA-256
hashes, each code is accepted once, and wrong answers are rate limited.

## Installing

```shell
cargo add laravel-two-factor
```

Register the provider in `src/app.rs`, then implement `TwoFactorAuthenticatable` for your user:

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

Once the provider is registered, run its migrations to create the `two_factor_credentials` and
`two_factor_recovery_codes` tables:

```shell
laravel migrate
```

## Turning it on

`enable` stores a new secret and recovery codes and returns what the user needs to set up their
app. Two-factor authentication stays off until `confirm` accepts a code from the app:

```rust,no_run
# use laravel_two_factor::TwoFactorAuthenticatable;
use laravel_two_factor as two_factor;

# async fn setup<U: TwoFactorAuthenticatable>(user: &U, code_from_the_app: &str) -> laravel::Result<()> {
let setup = two_factor::enable(user).await?;

let qr_code = setup.qr_code_svg(); // an <svg> to show on the settings page
let typed_key = setup.setup_key().as_str(); // for users who can't scan
let recovery_codes: Vec<&str> = setup.recovery_codes().iter().map(|code| code.as_str()).collect();
# let _ = (qr_code, typed_key, recovery_codes);

// Later, when the user submits their first code...
two_factor::confirm(user, code_from_the_app).await?;
# Ok(())
# }
```

A wrong code fails validation on the `code` field, so forms show the message next to it. Use
`two_factor::disable(user)` to turn it off (ask for the password first, such as with the
`current_password` rule), `two_factor::regenerate_recovery_codes(user)` for new codes, and
`two_factor::remaining_recovery_codes(user)` to warn users who are running out.

## The login challenge

In your login handler, check the password without logging the user in. When they have two-factor
authentication, start a challenge and send them to your challenge page:

```rust,no_run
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
use laravel_two_factor::{self as two_factor, TwoFactorRoutes};

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

pub async fn login(auth: Auth<User>, session: Session, Valid(form): Valid<Login>) -> laravel::Result<Redirect> {
    let Some(user) = auth.validate(&form.email, &form.password).await? else {
        invalid!(email => "These credentials do not match our records.");
    };

    if two_factor::is_enabled(&user).await? {
        two_factor::challenge(&user).remember(form.remember).start(&session)?;

        return Ok(Redirect::to("/two-factor-challenge"));
    }

    auth.login(&user).remember(form.remember).await?;

    Ok(Redirect::to("/dashboard"))
}

pub fn routes(route: &mut Router) {
    route.post("/login", login);
    route.two_factor_challenge::<User>();
}
```

`two_factor_challenge` registers `POST /two-factor-challenge`, handled by
`laravel_two_factor::handlers::login`: the route Laravel calls `two-factor.login`, since Laravel for
Rust names a route by its handler. It takes a `code` or a `recovery_code`, logs the user in, and
redirects to `TWO_FACTOR_REDIRECT` (or answers `204` to JSON requests). The route is registered at
the end of the statement, so you can give it middleware first, as in
`route.two_factor_challenge::<User>().middleware(Throttle::per_minute(10))`. The page that shows the form is yours; `two_factor::has_pending_challenge(&session)`
tells it whether a login is waiting. A body with both a `code` and a `recovery_code`, or neither,
fails validation without using one of the user's attempts. To redirect somewhere else, such as the
intended page, write your own handler: read the answer with `ChallengeAnswer::from_request` and pass
it to `two_factor::pass_challenge`. Throttle your login route as the framework's
authentication guide shows; the challenge throttles answers itself.

## Requiring two-factor authentication

`Required` lets only users with two-factor authentication enabled through. Others get a `403`, or
a redirect to your setup page:

```rust,no_run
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

## Passkeys

A passkey already proves possession of a device and the user's presence, so
[`laravel-passkeys`](https://crates.io/crates/laravel-passkeys) logs users in without this
challenge by default. Turn on its `two-factor` feature and register its routes with
`passkeys_with_two_factor` to ask for the code after a passkey too.

## Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `TWO_FACTOR_ISSUER` | `APP_NAME` | The name authenticator apps show next to the account; it can't contain `:` |
| `TWO_FACTOR_RECOVERY_CODES` | `8` | How many recovery codes a user gets |
| `TWO_FACTOR_WINDOW` | `1` | How many 30-second steps a code may be early or late |
| `TWO_FACTOR_ATTEMPTS_PER_MINUTE` | `5` | Answers a pending login may submit per minute; a correct one starts the count over |
| `TWO_FACTOR_REDIRECT` | `/` | Where the challenge route sends users who pass it |

## Cargo features

An application needs none of these: its own `laravel-rust` database driver feature is enough. They
exist so the crate builds on its own, because `laravel-rust` 0.1 doesn't compile with its `database`
feature unless a driver is enabled too. For the same reason the workspace's feature check skips the
driverless combinations through `.cargo/hack-flags`.

| Feature | Enables |
| --- | --- |
| `database-sqlite` | `laravel-rust/database-sqlite` |
| `database-postgres` | `laravel-rust/database-postgres` |
| `database-mysql` | `laravel-rust/database-mysql` |

## License

MIT
