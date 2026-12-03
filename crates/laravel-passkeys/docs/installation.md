# Installation and Configuration

- [Introduction](#introduction)
- [Installation](#installation)
    - [Your user type](#your-user-type)
    - [Registering the provider](#registering-the-provider)
    - [Your routes](#your-routes)
    - [Running the migration](#running-the-migration)
- [The relying party](#the-relying-party)
    - [Local development](#local-development)
- [Configuration](#configuration)
    - [Checks at boot](#checks-at-boot)
    - [Overriding configuration in code](#overriding-configuration-in-code)
- [The cache store](#the-cache-store)
- [Cargo features](#cargo-features)

<a name="introduction"></a>
## Introduction

`laravel-passkeys` lets users log in with passkeys: Face ID, Touch ID, Windows Hello, a password manager, or a security key, without typing a username or a password. A user registers a passkey from a settings page while logged in, and from then on logs in by choosing it in the browser's dialog or autofill.

The server side of WebAuthn comes from [`webauthn-rs`](https://crates.io/crates/webauthn-rs). The crate gives you a function for each step of a ceremony, optional handlers that serve those functions as JSON, and a `passkeys` table. It registers no routes and knows no URLs: your application serves the handlers, or handlers of its own, at the paths it chooses. The browser side is yours as well: the browser's own WebAuthn methods, the optional [`@sanlilab/laravel-passkeys`](javascript.md#the-browser-package) package, or any other WebAuthn client, as [The Browser Side](javascript.md) explains. The server stores only public keys, so its database holds nothing that logs anyone in.

The crate plugs into the framework's session authentication. Read the framework's `authentication.md`, `session.md`, and `cache.md` guides first.

<a name="installation"></a>
## Installation

Add the crate to your application:

```shell
cargo add laravel-passkeys
```

Then implement `PasskeyUser` for your user model, register the service provider and your routes, and run the migration.

<a name="your-user-type"></a>
### Your user type

`PasskeyUser` extends the framework's `Authenticatable`:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User {
#     pub id: i64,
#     pub name: String,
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

    fn passkey_display_name(&self) -> String {
        self.name.clone()
    }

    async fn find_for_passkey(id: i64) -> laravel::Result<Option<Self>> {
        Self::find(id).await
    }
}
# }
```

- `PASSKEY_TYPE` is stored with each passkey. A passkey logs in only a user of the type it was registered for, so every user type that has passkeys needs a name of its own. The trait gives the constant no default.
- `passkey_username` is the account name the browser and the password manager show next to the passkey, such as an email address. `passkey_display_name` is a friendlier name shown with it, and defaults to the username. Both are copied onto the authenticator when the passkey is registered, so a later change doesn't reach passkeys that already exist.
- `find_for_passkey` loads the owner of the passkey a login presents. Return `None` to keep a user out, such as a suspended account: their passkeys then fail to log in, and they stay registered.

The user's key may be an integer, a UUID, a ULID, or a string. The table stores it as text.

<a name="registering-the-provider"></a>
### Registering the provider

Register `PasskeysServiceProvider` in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_passkeys::PasskeysServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(PasskeysServiceProvider);
});
```

The provider registers the [configuration](#configuration), the migration, and the relying party, and [checks the settings](#checks-at-boot) when the application boots. It registers no routes.

<a name="your-routes"></a>
### Your routes

A passkey takes six routes: two to register one, two to log in with one, and two for a settings page to list and delete them. The crate's functions do the work, and `laravel_passkeys::handlers` has a thin handler over each that answers in JSON:

| Handler | Calls | Does |
| --- | --- | --- |
| `options` | `registration_options` | Starts [registering a passkey](registering.md) for the logged-in user |
| `store` | `register` | Verifies the new passkey and stores it |
| `index` | `passkeys` | [Lists](managing.md) the user's passkeys |
| `destroy` | `delete` | Deletes one of them |
| `login_options` | `login_options` | Starts a [login](login.md) |
| `login` | `verify_login` | Verifies the passkey and logs its owner in |

Register them with your `web` routes, because a ceremony keeps its ID in the session, at paths you choose. Put the four that manage passkeys behind `Authenticate`. The paths below are this guide's choice, and the other guides use them too:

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
use laravel::auth::Authenticate;
use laravel::prelude::*;
use laravel_passkeys::handlers;

pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.post("/user/passkeys/options", handlers::options::<User>);
        route.post("/user/passkeys", handlers::store::<User>);
        route.get("/user/passkeys", handlers::index::<User>);
        route.delete("/user/passkeys/{passkey}", handlers::destroy::<User>);
    });
    route.post("/login/passkey/options", handlers::login_options);
    route.post("/login/passkey", handlers::login::<User>);
}
```

The management handlers take the user from the framework's `Authenticated`, so a guest who reaches one without `Authenticate` still gets the framework's unauthenticated response, and nothing runs. The login handlers count each client's requests themselves, as [Security Notes](security.md#rate-limits) describes.

When a route needs to do more, such as asking for a two-factor code after a passkey or recording a login, write its handler yourself around the same function. [Registering Passkeys](registering.md#registering-from-your-own-handlers) and [Logging In](login.md#verifying-a-login-in-your-own-handler) show how. The browser calls whichever URLs you chose.

<a name="running-the-migration"></a>
### Running the migration

Once the provider is registered, run the migrations to create the `passkeys` table:

```shell
laravel migrate
```

| Column | Holds |
| --- | --- |
| `authenticatable_type`, `authenticatable_id` | The owner's `PASSKEY_TYPE` and key. Indexed together |
| `user_handle` | The random UUID the authenticator stores as the user's ID |
| `credential_id` | The SHA-256 of the passkey's credential ID, with a unique index |
| `name` | The name the user gave it |
| `credential` | The `webauthn-rs` credential as JSON: the public key and what the authenticator reported at registration |
| `sign_count` | The highest signature counter a login has shown, or `0` |
| `last_used_at` | When the passkey last logged its owner in |
| `created_at`, `updated_at` | Timestamps |

<a name="the-relying-party"></a>
## The relying party

In WebAuthn, your application is the relying party. A browser binds each passkey to the relying party's ID, a domain, and only offers the passkey on pages of that domain. The crate builds the relying party from `APP_URL` unless you configure it:

- The origin is `PASSKEYS_ORIGIN`, or `APP_URL`. Logins and registrations are accepted only from that exact origin: its scheme, host, and port. Subdomains and other ports are refused.
- The relying party ID is `PASSKEYS_RP_ID`, or the origin's host. It must be the origin's host or a domain the host belongs to: an origin of `https://login.example.com` may use `example.com` or `login.example.com`.
- The name browsers show while asking for a passkey is `PASSKEYS_RP_NAME`, or `APP_NAME`.

Choose the relying party ID before users register passkeys, and keep it. Passkeys registered under one ID never work under another, so changing it, or moving the application to another domain, leaves every user without their passkeys.

<a name="local-development"></a>
### Local development

Browsers allow passkeys only on HTTPS origins and on `http://localhost`. Use `APP_URL=http://localhost:8000`, with the port your server listens on, rather than `http://127.0.0.1:8000`: an origin whose host is an IP address has no domain to be the relying party ID, so the application doesn't boot with it.

<a name="configuration"></a>
## Configuration

The crate reads these environment variables into the `PasskeysConfig` section:

| Variable | Field | Means | Default |
| --- | --- | --- | --- |
| `PASSKEYS_RP_ID` | `relying_party_id` | The domain passkeys are bound to | The origin's host |
| `PASSKEYS_ORIGIN` | `origin` | The one origin browsers may call from | `APP_URL` |
| `PASSKEYS_RP_NAME` | `relying_party_name` | The name browsers show while asking for a passkey | `APP_NAME` |
| `PASSKEYS_ATTEMPTS_PER_MINUTE` | `attempts_per_minute` | Passkey logins each client may attempt per minute. A successful login starts the count over | `10` |
| `PASSKEYS_LOGIN_OPTIONS_PER_MINUTE` | `login_options_per_minute` | Passkey logins each client may start per minute, by asking for login options | `30` |

The crate has no setting for where the browser goes after a login: the browser code that made the request picks that, because only your application knows its URLs.

[Security Notes](security.md#rate-limits) describes how the two login limits count.

<a name="checks-at-boot"></a>
### Checks at boot

The provider builds the relying party when the application boots, so settings that can't work stop a deployment instead of every passkey. Booting fails with `PasskeyError::Configuration`, and a message that names the setting, when:

- The origin isn't a URL, or has no host.
- The relying party ID isn't the origin's host or a domain it belongs to, or the origin's host is an IP address.
- `PASSKEYS_ATTEMPTS_PER_MINUTE` or `PASSKEYS_LOGIN_OPTIONS_PER_MINUTE` is `0`, which would refuse every login.

<a name="overriding-configuration-in-code"></a>
### Overriding configuration in code

`PasskeysServiceProvider` registers the section from the environment before your application's own configuration runs, so you can change a field in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_passkeys::{PasskeysConfig, PasskeysServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(PasskeysServiceProvider);
    })
    .with_config(|config, _| {
        let passkeys = config.section_mut::<PasskeysConfig>();
        passkeys.relying_party_id = Some("example.com".to_owned());
        passkeys.relying_party_name = Some("Acme".to_owned());
    });
```

Read the section anywhere with `laravel::config().section::<PasskeysConfig>()`, or take a `Section<PasskeysConfig>` argument in a handler.

<a name="the-cache-store"></a>
## The cache store

Between the request for options and the browser's answer, a ceremony's state waits in the default cache store, and the login rate limits count there too. When the application runs on more than one server or process, the cache must be one they share: set `CACHE_STORE=database` or `CACHE_STORE=redis`. With the `memory` store, the default when `CACHE_STORE` isn't set, an answer that reaches another server than its options fails with `PasskeyError::NoCeremony`. With the `discard` store, every answer fails that way. [Security Notes](security.md#ceremonies) explains why the state lives in the cache.

<a name="cargo-features"></a>
## Cargo features

| Feature | Enables |
| --- | --- |
| `database-sqlite` | `laravel-rust/database-sqlite` |
| `database-postgres` | `laravel-rust/database-postgres` |
| `database-mysql` | `laravel-rust/database-mysql` |

The crate doesn't depend on `laravel-two-factor`. An application that has both [composes them](two-factor.md) in its own login handler.

An application needs none of the `database-*` features: its own `laravel-rust` database driver feature is enough. They exist so the crate builds on its own, because `laravel-rust` 0.1 doesn't compile with its `database` feature unless a driver is enabled too.
