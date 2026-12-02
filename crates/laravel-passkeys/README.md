# laravel-passkeys

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Passwordless login with passkeys for [Laravel for Rust](https://github.com/laravel/rust-framework),
built on [`webauthn-rs`](https://docs.rs/webauthn-rs).

Users register passkeys from their settings page, then log in with Face ID, Touch ID, Windows Hello,
a password manager, or a security key, without typing a username. The routes are opt-in, the
credentials live in a `passkeys` table, and a small TypeScript package in [`js/`](https://github.com/sanlilab/laravel-rust-auth/tree/main/crates/laravel-passkeys/js) runs the
browser side.

## Installing

```shell
cargo add laravel-passkeys
```

Register the provider, implement `PasskeyUser` for your user, and add the routes to your `web`
routes:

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
use laravel_passkeys::{PasskeyRoutes, PasskeysServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(PasskeysServiceProvider);
    })
    .with_routing(|routing, _| {
        routing.web(|route| {
            route.passkeys::<User>();
        });
    });
```

Once the provider is registered, run its migrations to create the `passkeys` table:

```shell
laravel migrate
```

`find_for_passkey` is where you keep users out, such as suspended accounts: return `None` and their
passkeys stop working.

## Routes

| Route | Who | Handler in `laravel_passkeys::handlers` | Does |
| --- | --- | --- | --- |
| `POST /passkeys/options` | logged in | `options` | Starts registering a passkey |
| `POST /passkeys` | logged in | `store` | Verifies and stores it: `{ "name": "MacBook", "credential": ... }` |
| `GET /passkeys` | logged in | `index` | Lists the user's passkeys |
| `DELETE /passkeys/{passkey}` | logged in | `destroy` | Deletes one of them |
| `POST /passkeys/login/options` | anyone | `login_options` | Starts a login with any of the user's passkeys |
| `POST /passkeys/login` | anyone | `login` | Verifies the passkey and logs its owner in: `{ "credential": ..., "remember": false }` |

Laravel for Rust names a route by its handler, as `route:list` shows and `route!` links, so the
route Laravel would call `passkeys.index` is `laravel_passkeys::handlers::index`, and
`passkeys.login.options` is `handlers::login_options`. You may register the handlers yourself under
other paths. `laravel_passkeys::passkeys(&user)` and `laravel_passkeys::delete(&user, id)` back a
settings page of your own.

`route.passkeys::<User>()` registers the routes at the end of the statement, so you can give them
middleware first: `middleware` for every route, `management_middleware` for the four that manage
the logged-in user's passkeys (it runs after `Authenticate`), and `login_middleware` for the two
login routes:

```rust,no_run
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
# #[laravel::http::middleware]
# async fn confirm_password(request: laravel::http::Request, next: laravel::http::Next) -> laravel::http::Response { next.run(request).await }
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel_passkeys::PasskeyRoutes;

pub fn routes(route: &mut Router) {
    route
        .passkeys::<User>()
        .management_middleware(confirm_password)
        .login_middleware(Throttle::per_minute(10));
}
```

Between the options request and the answer, a ceremony's state lives in the cache under a random ID
that the session holds. Each ceremony works once, even when a client sends the same session cookie
again, and expires with the browser's five-minute timeout. When more than one server runs the app,
use a cache store they share (`CACHE_STORE=database` or `redis`); the `discard` store keeps nothing,
so passkeys can't work with it. A registration belongs to the user who asked for its options.

Logins are rate limited per client (`PASSKEYS_ATTEMPTS_PER_MINUTE`). An authenticator that keeps a
signature counter, such as a security key, raises it with every login, and a login whose counter
isn't above the last one seen is rejected, which catches a cloned authenticator once both copies
are used. Synced passkeys, such as those in iCloud Keychain or Google Password Manager, keep no
counter, so this check doesn't apply to them.

Logging in asks for no username, so the registration options require a discoverable passkey
(`residentKey: "required"`). Any WebAuthn client, such as a native app, may pass them to the
authenticator unchanged.

## The browser side

The [`js/`](https://github.com/sanlilab/laravel-rust-auth/tree/main/crates/laravel-passkeys/js) folder is an npm package (`@sanlilab/laravel-passkeys`) with two helpers:

```ts
import { loginWithPasskey, registerPasskey } from "@sanlilab/laravel-passkeys";

await registerPasskey("MacBook");

const { redirect } = await loginWithPasskey({ remember: true });
window.location.assign(redirect);
```

## Passkeys and two-factor authentication

A passkey is already two factors: something the user has (the device holding the private key) and
something they are or know (the biometric or PIN the authenticator checks, which the server requires
through WebAuthn's user verification). So by default a passkey login skips the
[`laravel-two-factor`](https://crates.io/crates/laravel-two-factor) challenge, even for users who
turned on TOTP for their password logins.

To ask for the code after a passkey too, turn on the crate's `two-factor` feature and register the
routes with `passkeys_with_two_factor`:

```shell
cargo add laravel-passkeys --features two-factor
```

Your user must implement `TwoFactorAuthenticatable` as well. Users with two-factor authentication
enabled then get a pending challenge instead of a session, and the login answers
`{ "redirect": "/two-factor-challenge", "two_factor": true }`:

```rust,no_run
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
use laravel_two_factor::TwoFactorRoutes;

# #[cfg(feature = "two-factor")]
pub fn routes(route: &mut Router) {
    route.passkeys_with_two_factor::<User>();
    route.two_factor_challenge::<User>();
}
```

## Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `PASSKEYS_RP_ID` | `APP_URL`'s host | The domain passkeys are bound to |
| `PASSKEYS_ORIGIN` | `APP_URL` | The origin browsers must call from |
| `PASSKEYS_RP_NAME` | `APP_NAME` | The name browsers show while asking for a passkey |
| `PASSKEYS_ATTEMPTS_PER_MINUTE` | `10` | Passkey logins each client may attempt per minute |
| `PASSKEYS_REDIRECT` | `/` | Where the login response sends the browser |
| `PASSKEYS_TWO_FACTOR_REDIRECT` | `/two-factor-challenge` | Where users who still owe a code go, with `passkeys_with_two_factor` (`two-factor` feature) |

The application fails to boot when these don't form a valid relying party. Browsers only allow
passkeys on HTTPS origins and on `http://localhost`.

## Cargo features

| Feature | Enables |
| --- | --- |
| `two-factor` | `passkeys_with_two_factor` and `handlers::login_with_two_factor`, through `laravel-two-factor` |
| `database-sqlite` | `laravel-rust/database-sqlite` |
| `database-postgres` | `laravel-rust/database-postgres` |
| `database-mysql` | `laravel-rust/database-mysql` |

`two-factor` is off by default, so an app without two-factor authentication doesn't build
`laravel-two-factor`, `totp-rs` or `qrcode`.

An application needs none of the `database-*` features: its own `laravel-rust` database driver
feature is enough. They exist so the crate builds on its own, because `laravel-rust` 0.1 doesn't
compile with its `database` feature unless a driver is enabled too. For the same reason the
workspace's feature check skips the driverless combinations through `.cargo/hack-flags`, `two-factor`
on its own among them; the workspace's tests build it with every driver.

## License

MIT
