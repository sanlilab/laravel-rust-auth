# Managing Passkeys

- [Introduction](#introduction)
- [Listing passkeys](#listing-passkeys)
- [Deleting a passkey](#deleting-a-passkey)
- [A settings page of your own](#a-settings-page-of-your-own)
- [The handlers](#the-handlers)
- [Middleware for your routes](#middleware-for-your-routes)

<a name="introduction"></a>
## Introduction

A settings page lists the user's passkeys, with when each was registered and last used, and lets the user delete the ones they no longer have. Two functions do the work: `laravel_passkeys::passkeys(&user)` and `laravel_passkeys::delete(&user, id)`. Call them from your own handlers, such as for a page that renders on the server or an Inertia page, or serve the crate's JSON handlers `index` and `destroy` at paths of your own.

<a name="listing-passkeys"></a>
## Listing passkeys

`laravel_passkeys::passkeys(&user)` returns the user's passkeys as `Vec<RegisteredPasskey>`, oldest first. Each has the public fields `id`, `name`, `created_at`, and `last_used_at`, and serializes as:

```json
[
  { "id": 7, "name": "MacBook", "created_at": "2026-11-02T10:15:00Z", "last_used_at": "2026-12-01T08:30:00Z" },
  { "id": 9, "name": "iPhone", "created_at": "2026-11-20T18:02:00Z", "last_used_at": null }
]
```

Nothing in it is secret, and nothing in it identifies the passkey to an authenticator.

<a name="deleting-a-passkey"></a>
## Deleting a passkey

`laravel_passkeys::delete(&user, id)` deletes the user's passkey with that `id`. An `id` that isn't one of the user's passkeys fails with a `404`, so one user can't delete another's.

Deleting the row stops the passkey from logging in, at once. It doesn't remove the passkey from the user's device or password manager, which keeps offering it, and a login with it then fails with `PasskeyError::Rejected`. Tell the user to remove it there too.

The crate has no function to rename a passkey.

<a name="a-settings-page-of-your-own"></a>
## A settings page of your own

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

<a name="the-handlers"></a>
## The handlers

`handlers::index::<User>` answers `200` with the list above as JSON. `handlers::destroy::<User>` deletes the passkey whose key is the route's one parameter, such as `{passkey}` in `/user/passkeys/{passkey}`, and answers `204 No Content`, or `404` for a key that isn't one of the user's passkeys. Both take the user from the framework's `Authenticated`, so a guest gets the unauthenticated response even on a route without `Authenticate`.

Laravel for Rust names a route by its handler, as `route:list` shows, so link to one with `route!`, such as `route!(laravel_passkeys::handlers::index::<User>)`.

<a name="middleware-for-your-routes"></a>
## Middleware for your routes

The routes are yours, so their middleware is too. Put the four that manage passkeys behind `Authenticate`, and add what else they need, such as a [password confirmation](registering.md#asking-for-the-password-first) or a limit per user. The two login routes already count each client's requests, as [Security Notes](security.md#rate-limits) describes. A global `Throttle` caps passkey logins across all clients:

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
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel_passkeys::handlers;

pub fn routes(route: &mut Router) {
    route
        .middleware((Authenticate, Throttle::per_minute(30).bucket("passkeys")))
        .group(|route| {
            route.post("/user/passkeys/options", handlers::options::<User>);
            route.post("/user/passkeys", handlers::store::<User>);
            route.get("/user/passkeys", handlers::index::<User>);
            route.delete("/user/passkeys/{passkey}", handlers::destroy::<User>);
        });
    route
        .middleware(Throttle::per_minute(600).bucket("passkey-login").global())
        .group(|route| {
            route.post("/login/passkey/options", handlers::login_options);
            route.post("/login/passkey", handlers::login::<User>);
        });
}
```

A prefix works as for any route, such as `route.prefix("/account").group(..)`. The browser calls the URLs the routes end up at.
