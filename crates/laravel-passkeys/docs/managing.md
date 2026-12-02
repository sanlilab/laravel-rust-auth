# Managing Passkeys

- [Introduction](#introduction)
- [Listing passkeys](#listing-passkeys)
- [Deleting a passkey](#deleting-a-passkey)
- [A settings page of your own](#a-settings-page-of-your-own)
- [Middleware for the routes](#middleware-for-the-routes)
- [Registering the handlers yourself](#registering-the-handlers-yourself)

<a name="introduction"></a>
## Introduction

A settings page lists the user's passkeys, with when each was registered and last used, and lets the user delete the ones they no longer have. The routes `route.passkeys::<User>()` registers serve that page as JSON, and the functions `laravel_passkeys::passkeys` and `laravel_passkeys::delete` serve a page that renders on the server, such as an Inertia page.

<a name="listing-passkeys"></a>
## Listing passkeys

`GET /passkeys` answers with the logged-in user's passkeys, oldest first:

```json
[
  { "id": 7, "name": "MacBook", "created_at": "2026-11-02T10:15:00Z", "last_used_at": "2026-12-01T08:30:00Z" },
  { "id": 9, "name": "iPhone", "created_at": "2026-11-20T18:02:00Z", "last_used_at": null }
]
```

Each entry is a `RegisteredPasskey`, with the public fields `id`, `name`, `created_at`, and `last_used_at`. Nothing in it is secret, and nothing in it identifies the passkey to an authenticator.

<a name="deleting-a-passkey"></a>
## Deleting a passkey

`DELETE /passkeys/{passkey}` deletes the logged-in user's passkey with that `id`, and answers `204 No Content`. An `id` that isn't one of the user's passkeys answers `404`, so one user can't delete another's.

Deleting the row stops the passkey from logging in, at once. It doesn't remove the passkey from the user's device or password manager, which keeps offering it, and a login with it then fails with `PasskeyError::Rejected`. Tell the user to remove it there too.

The crate has no route to rename a passkey.

<a name="a-settings-page-of-your-own"></a>
## A settings page of your own

`laravel_passkeys::passkeys(&user)` returns the user's passkeys as `Vec<RegisteredPasskey>`, oldest first, and `laravel_passkeys::delete(&user, id)` deletes one, failing with a `404` for an `id` that isn't the user's. They're what the routes call:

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
use laravel::prelude::*;

pub async fn security(Authenticated(user): Authenticated<User>) -> laravel::Result<String> {
    let passkeys = laravel_passkeys::passkeys(&user).await?;
    let names: Vec<String> = passkeys.into_iter().map(|passkey| passkey.name).collect();

    Ok(format!("Your passkeys: {}", names.join(", ")))
}

pub async fn forget_passkey(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    laravel_passkeys::delete(&user, id).await?;

    Ok(Redirect::back().with("status", "The passkey can't log in anymore."))
}
```

<a name="middleware-for-the-routes"></a>
## Middleware for the routes

`route.passkeys::<User>()` registers the routes at the end of the statement, so you can give them middleware first:

| Method | Runs on |
| --- | --- |
| `middleware` | Every passkey route |
| `management_middleware` | The four routes that register, list, and delete the logged-in user's passkeys. It runs after `Authenticate`, so it can rely on a logged-in user |
| `login_middleware` | The two login routes |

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
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel_passkeys::PasskeyRoutes;

pub fn routes(route: &mut Router) {
    route
        .passkeys::<User>()
        .management_middleware(Throttle::per_minute(30).bucket("passkeys"))
        .login_middleware(Throttle::per_minute(600).bucket("passkey-login").global());
}
```

[Registering Passkeys](registering.md#asking-for-the-password-first) shows a password confirmation middleware for `management_middleware`, and [Security Notes](security.md#rate-limits) describes the limits each client already has on the login routes. The global `Throttle` above adds a cap across all clients.

`PasskeyRoutes` is implemented for the framework's `Router` only.

<a name="registering-the-handlers-yourself"></a>
## Registering the handlers yourself

To serve the routes under a prefix, register them in a group:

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
use laravel::prelude::*;
use laravel_passkeys::PasskeyRoutes;

pub fn routes(route: &mut Router) {
    route.prefix("/account").group(|route| {
        route.passkeys::<User>();
    });
}
```

The routes are then `/account/passkeys/options`, `/account/passkeys/login`, and so on, and the browser package takes `{ prefix: "/account/passkeys" }`.

The handlers are public in `laravel_passkeys::handlers`, generic over your user type, so you can also register each one yourself, under any path and with any middleware. Register `options`, `store`, `index`, and `destroy` behind `Authenticate`, and all six in your `web` routes. A handler of your own can call one and add to it, such as recording a passkey login:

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
use laravel::auth::{Auth, Authenticate};
use laravel::prelude::*;
use laravel_passkeys::{LoginResponse, handlers};

pub async fn login(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Json<LoginResponse>> {
    let response = handlers::login::<User>(auth, session, request).await?;
    // The user is logged in: record the login...

    Ok(response)
}

pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.post("/passkeys/options", handlers::options::<User>);
        route.post("/passkeys", handlers::store::<User>);
        route.get("/passkeys", handlers::index::<User>);
        route.delete("/passkeys/{passkey}", handlers::destroy::<User>);
    });
    route.post("/passkeys/login/options", handlers::login_options);
    route.post("/passkeys/login", login);
}
```

Laravel for Rust names a route by its handler, as `route:list` shows, so the route Laravel calls `passkeys.index` is `laravel_passkeys::handlers::index`, and `passkeys.login.options` is `handlers::login_options`. Link to one with `route!`, such as `route!(laravel_passkeys::handlers::index::<User>)`.
