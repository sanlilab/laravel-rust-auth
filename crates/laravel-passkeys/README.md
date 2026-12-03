# laravel-passkeys

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Passwordless login with passkeys for [Laravel for Rust](https://github.com/laravel/rust-framework), built on [`webauthn-rs`](https://crates.io/crates/webauthn-rs).

Users register passkeys from their settings page, then log in with Face ID, Touch ID, Windows Hello, a password manager, or a security key, without typing a username. The crate is a library: a function for each step of a ceremony, and optional thin handlers that serve them as JSON. It registers no routes and knows no URLs, so your application serves every route at the paths it chooses. The server stores only public keys in a `passkeys` table, each ceremony works once, and logins are rate limited, whichever handler calls the functions.

## Installation

```shell
cargo add laravel-passkeys
```

Implement `PasskeyUser` for your user, register the provider, and serve the handlers in your `web` routes, at paths of your choice:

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
use laravel_passkeys::PasskeyUser;

impl PasskeyUser for User {
    const PASSKEY_TYPE: &'static str = "user";

    fn passkey_username(&self) -> String {
        self.email.clone()
    }

    async fn find_for_passkey(id: i64) -> laravel::Result<Option<Self>> {
        Self::find(id).await
    }
}
# }
# use app::User;
use laravel::Application;
use laravel::auth::Authenticate;
use laravel_passkeys::{PasskeysServiceProvider, handlers};

Application::configure()
    .with_providers(|providers| {
        providers.add(PasskeysServiceProvider);
    })
    .with_routing(|routing, _| {
        routing.web(|route| {
            route.middleware(Authenticate).group(|route| {
                route.post("/user/passkeys/options", handlers::options::<User>);
                route.post("/user/passkeys", handlers::store::<User>);
                route.get("/user/passkeys", handlers::index::<User>);
                route.delete("/user/passkeys/{passkey}", handlers::destroy::<User>);
            });
            route.post("/login/passkey/options", handlers::login_options);
            route.post("/login/passkey", handlers::login::<User>);
        });
    });
```

Then run `laravel migrate` to create the `passkeys` table. The relying party defaults to your `APP_URL`, and the application doesn't boot when the settings can't work. With more than one server, use a shared cache store (`CACHE_STORE=database` or `redis`): a ceremony's state waits there between its two requests.

## Example

Each handler is a few lines over a function: `registration_options` and `register` add a passkey, `login_options` and `verify_login` log in with one, and `passkeys` and `delete` back a settings page. Call the functions from handlers of your own to do more. `verify_login` returns the passkey's owner without logging them in, so your handler decides what follows, such as a two-factor challenge:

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
# }
# use app::User;
use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use laravel_passkeys::LoginCredential;

#[laravel::input]
#[validate(anyone)]
pub struct PasskeyLogin {
    credential: LoginCredential,
    #[serde(default)]
    remember: bool,
}

pub async fn login(auth: Auth<User>, session: Session, login: ValidRequest<PasskeyLogin>) -> laravel::Result<Redirect> {
    let user: User = laravel_passkeys::verify_login(&session, login.request(), &login.credential).await?;
    auth.login(&user).remember(login.remember).await?;

    Ok(Redirect::to("/dashboard"))
}
```

The browser side speaks WebAuthn's own JSON, so any client works: the browser's `PublicKeyCredential.parseCreationOptionsFromJSON`, `parseRequestOptionsFromJSON` and `toJSON()`, another WebAuthn library, or the optional [`@sanlilab/laravel-passkeys`](https://github.com/sanlilab/laravel-rust-auth/tree/main/crates/laravel-passkeys/js) package, which also covers browsers without those methods. You pass it the URLs of your routes:

```ts
import { loginWithPasskey, registerPasskey } from "@sanlilab/laravel-passkeys";

// On the settings page, for a logged-in user...
await registerPasskey({ optionsUrl: "/user/passkeys/options", url: "/user/passkeys", name: "MacBook" });

// On the login page...
const { two_factor } = await loginWithPasskey({ optionsUrl: "/login/passkey/options", url: "/login/passkey" });
window.location.assign(two_factor ? "/two-factor-challenge" : "/dashboard");
```

`handlers::login` skips the [`laravel-two-factor`](https://crates.io/crates/laravel-two-factor) challenge, because the authenticator already checked the user's biometric or PIN. A login handler of your own can ask for the code after a passkey too.

## Documentation

The guides cover every function, option, error, and limit. They ship inside the crate, in its `docs/` directory, so the copy in your Cargo registry matches the version in your `Cargo.lock`.

- [Installation and Configuration](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/installation.md): your user type, your routes, the table, the relying party, the `PASSKEYS_*` variables, and the cache store.
- [Registering Passkeys](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/registering.md): `registration_options` and `register`, the options and credential JSON, what is stored, errors, the handlers, and password confirmation.
- [Logging In](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/login.md): `login_options` and `verify_login`, the options and credential JSON, what a login checks, errors, and the handlers.
- [Managing Passkeys](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/managing.md): `passkeys` and `delete`, a settings page of your own, the handlers, and middleware for your routes.
- [The Browser Side](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/javascript.md): the wire format, the browser's own JSON methods and which browsers have them, autofill, CSRF, and the optional browser package.
- [Passkeys and Two-Factor Authentication](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/two-factor.md): asking for a `laravel-two-factor` code after a passkey, in your own login handler.
- [Security Notes](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/security.md): what is stored, ceremonies, the shared cache, the signature counter, and rate limits.
- [Testing](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/testing.md): tests without an authenticator, and a software authenticator for full ceremonies.

## Agent skill

The crate also ships an [Agent Skill](https://agentskills.io) that points coding agents at the guides for your installed version and lists the rules they most often get wrong. Install it into your application with:

```shell
npx skills add sanlilab/laravel-rust-auth --skill laravel-passkeys
```

## License

MIT
