# Authenticating Requests

- [Introduction](#introduction)
- [Protecting routes](#protecting-routes)
- [When a token authenticates](#when-a-token-authenticates)
- [Several user types](#several-user-types)
- [Keeping users out](#keeping-users-out)
- [Throttling](#throttling)

<a name="introduction"></a>
## Introduction

`ApiTokens<U>` is a request guard: it authenticates a request by the token in its `Authorization: Bearer` header, and finds the user of type `U` the token belongs to. You protect routes with it through the framework's `Authenticate::via`, and your handlers then get the user from `Authenticated<User>`, `Auth<User>`, or `request.user()`, as they would with the session.

Register one guard per user type with `app.instance(ApiTokens::<User>::new())`, as [Installation](installation.md#registering-the-provider-and-the-guard) shows.

<a name="protecting-routes"></a>
## Protecting routes

Put the routes that clients call with a token in `src/routes/api.rs`, behind `Authenticate::via`:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_api_tokens::HasApiTokens for User {
#     const TOKENABLE_TYPE: &'static str = "user";
#     async fn find_for_api_token(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
use laravel::auth::Authenticate;
use laravel::prelude::*;
use laravel_api_tokens::ApiTokens;

pub fn routes(route: &mut Router) {
    route.middleware(Authenticate::via::<ApiTokens<User>>()).group(|route| {
        route.get("/me", me);
    });
}

async fn me(Authenticated(user): Authenticated<User>) -> String {
    user.email
}
```

The framework adds `/api` to every route in that file, so a client calls `GET /api/me` with `Authorization: Bearer <token>`. A request without a token, or with one the guard doesn't accept, gets the framework's unauthenticated response: a `401` for a request that expects JSON, or a redirect to the login page for a browser.

The `api` group fits token routes because it has no session and no CSRF protection. A client such as a CLI or a server sends no session cookie and no CSRF token, so the `web` group would refuse its `POST` requests before the guard ran. The guard itself reads only the header, so it works in any group.

<a name="when-a-token-authenticates"></a>
## When a token authenticates

The guard accepts a token when all of these hold:

1. The header holds a token in the `{prefix}{id}|{secret}` form. The prefix is optional.
2. A row with that `id` exists, so the token hasn't been revoked.
3. The SHA-256 hash of the secret matches the stored hash, compared in constant time.
4. The token's `tokenable_type` is the guard's `U::TOKENABLE_TYPE`.
5. Its `expires_at` is empty or still in the future.
6. Its `tokenable_id` parses as a key of `U`, and `U::find_for_api_token` returns a user for it.

When any of them fails, the guard returns no user, and the request gets the unauthenticated response. The response doesn't say which check failed. A database error while checking fails the request with a server error instead.

When the token passes, the guard:

- Writes the current time to the token's `last_used_at`. That's one database write on every authenticated request.
- Remembers the token for the rest of the request, so [`AccessToken::current()`](abilities.md#checking-abilities-in-a-handler) returns it and [`Abilities`](abilities.md#checking-abilities-with-middleware) can check it.

<a name="several-user-types"></a>
## Several user types

Each user type that owns tokens implements `HasApiTokens` with its own `TOKENABLE_TYPE` and gets its own guard. Every type shares the `personal_access_tokens` table, and the `tokenable_type` column tells the owners apart. An `Admin` type next to `User` looks like this:

```rust,no_run
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_api_tokens::HasApiTokens for User {
#     const TOKENABLE_TYPE: &'static str = "user";
#     async fn find_for_api_token(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# #[model]
# #[derive(Authenticatable)]
# pub struct Admin { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
use laravel_api_tokens::HasApiTokens;

impl HasApiTokens for Admin {
    const TOKENABLE_TYPE: &'static str = "admin";

    async fn find_for_api_token(id: i64) -> laravel::Result<Option<Self>> {
        Self::find(id).await
    }
}
# }
# use app::{Admin, User};
use laravel::Application;
use laravel::auth::Authenticate;
use laravel::prelude::*;
use laravel_api_tokens::{ApiTokens, ApiTokensServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(ApiTokensServiceProvider);
    })
    .with_services(|app| {
        app.instance(ApiTokens::<User>::new());
        app.instance(ApiTokens::<Admin>::new());
    })
    .with_routing(|routing, _| {
        routing.api(|route| {
            route.middleware(Authenticate::via::<ApiTokens<Admin>>()).group(|route| {
                route.get("/admin/me", admin_me);
            });
        });
    });

async fn admin_me(Authenticated(admin): Authenticated<Admin>) -> String {
    admin.email
}
```

A user's token gets a `401` from `/api/admin/me`, and an admin's token gets a `401` from the routes behind `ApiTokens<User>`, even when a user and an admin have the same key. That holds only while the two names differ. Never reuse one `TOKENABLE_TYPE` for two types, and never change one after tokens exist: the stored tokens keep the old name, and the guard stops accepting them.

<a name="keeping-users-out"></a>
## Keeping users out

The guard asks `find_for_api_token` for the user on every request, so it's where you decide who may use tokens. Return `None` for a suspended or deleted account, and every token of that user gets a `401` from the next request on:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# use laravel::time::Timestamp;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken>, pub suspended_at: Option<Timestamp> }
use laravel_api_tokens::HasApiTokens;

impl HasApiTokens for User {
    const TOKENABLE_TYPE: &'static str = "user";

    async fn find_for_api_token(id: i64) -> laravel::Result<Option<Self>> {
        Ok(Self::find(id).await?.filter(|user| user.suspended_at.is_none()))
    }
}
# }
```

The tokens stay in the table, so they work again when the method returns the user again. To end them for good, [revoke them](tokens.md#revoking-tokens) with `user.revoke_tokens()`.

<a name="throttling"></a>
## Throttling

The crate doesn't rate limit requests that present a token. A wrong token costs an attacker one request each, and the 40-character random secret leaves nothing to guess. Your API still needs a limit to protect itself from a client that sends too many requests. Add the framework's `Throttle` after `Authenticate::via`, so it counts each user's requests rather than their IP address's:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_api_tokens::HasApiTokens for User {
#     const TOKENABLE_TYPE: &'static str = "user";
#     async fn find_for_api_token(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel_api_tokens::ApiTokens;

pub fn routes(route: &mut Router) {
    route
        .middleware(Authenticate::via::<ApiTokens<User>>())
        .middleware(Throttle::per_minute(60))
        .group(|route| {
            route.get("/servers", async || "Servers");
        });
}
```

The framework's `rate-limiting.md` guide covers buckets, several limits, and the cache store the counters need.
