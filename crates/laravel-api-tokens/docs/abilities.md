# Token Abilities

- [Introduction](#introduction)
- [Checking abilities with middleware](#checking-abilities-with-middleware)
- [Checking abilities in a handler](#checking-abilities-in-a-handler)
- [Requests the session authenticated](#requests-the-session-authenticated)
- [Errors](#errors)

<a name="introduction"></a>
## Introduction

Abilities limit what a token may do, whatever its owner may do. A user who gives a CI job a token with only `servers:deploy` knows the job can't delete a server, even though the user can. Abilities are strings your application chooses when it [creates a token](tokens.md#creating-tokens), such as `servers:read`. The ability `*` allows everything.

Abilities belong to tokens, not to users. They narrow a token: they never grant a user something your authorization rules don't. Check the user's own permissions with the framework's policies and gates as usual, and check the token's abilities on top.

<a name="checking-abilities-with-middleware"></a>
## Checking abilities with middleware

The `Abilities` middleware lets a request through only when the token it authenticated with has the abilities:

- `Abilities::all([...])` requires every one of them.
- `Abilities::any([...])` requires at least one.

Put it after `Authenticate::via`, which is the middleware that finds the token:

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
use laravel_api_tokens::{Abilities, ApiTokens};

pub fn routes(route: &mut Router) {
    route.middleware(Authenticate::via::<ApiTokens<User>>()).group(|route| {
        route.get("/servers", async || "Servers").middleware(Abilities::all(["servers:read"]));
        route
            .post("/deploys", async || "Deploying")
            .middleware(Abilities::all(["servers:read", "servers:deploy"]));
        route
            .delete("/servers/{server}", async || "Deleted")
            .middleware(Abilities::any(["servers:delete", "servers:admin"]));
    });
}
```

A token that lacks an ability gets a `403` with `ApiTokenError::MissingAbility`, which names one ability: for `all`, the first one the token lacks, and for `any`, the first one listed. A request that didn't authenticate with a token gets a `401` with `ApiTokenError::NoToken`.

Both take at least one ability. An empty list would require nothing, so it doesn't compile:

```rust,compile_fail
let nothing = laravel_api_tokens::Abilities::any::<&str, 0>([]);
```

<a name="checking-abilities-in-a-handler"></a>
## Checking abilities in a handler

`AccessToken::current()` returns the token the current request authenticated with, or `None` when it didn't use one. Its fields are `id`, `name`, `abilities`, and `expires_at`, and `can` and `cant` check an ability, with `*` allowing everything:

```rust
use laravel::prelude::*;
use laravel_api_tokens::AccessToken;

pub async fn destroy(Params(server): Params<i64>) -> laravel::Result<String> {
    let token = AccessToken::current().or_abort(401)?;
    laravel::abort_if(token.cant("servers:delete") && token.cant("servers:admin"), 403)?;

    Ok(format!("Deleting server {server}"))
}
```

Check in the handler when the ability depends on the request, such as one handler that needs a different ability for each action, or when one handler serves requests with and without a token.

`AccessToken::current()` reads the request's context, so call it while the framework handles the request. Outside the application, such as in a thread or task the framework didn't start, it panics.

A `PersonalAccessToken` you loaded from the database, such as from `user.tokens()`, has `can` and `cant` too.

<a name="requests-the-session-authenticated"></a>
## Requests the session authenticated

A request that the session authenticated, such as one from your own frontend, has no token, so `AccessToken::current()` is `None` and `Abilities` answers it with a `401`, even though the user is logged in.

Sanctum differs here. Its guard also authenticates first-party session requests, and treats them as holding every ability. This crate keeps the two apart, so a route that checks abilities serves only tokens. To serve logged-in users on a route that also takes tokens, leave `Abilities` off the route and check the token in the handler only when there is one:

```rust
use laravel::prelude::*;
use laravel_api_tokens::AccessToken;

pub async fn index() -> laravel::Result<&'static str> {
    if let Some(token) = AccessToken::current() {
        laravel::abort_if(token.cant("servers:read"), 403)?;
    }

    Ok("Servers")
}
```

Authenticate such a route with `Authenticate::via::<ApiTokens<User>>().or_session()`: it tries the token first and falls back to the session. The fallback reads the session, so the route needs one, as the framework's `authentication.md` guide describes under fallback guards.

<a name="errors"></a>
## Errors

`ApiTokenError` is the error the `Abilities` middleware returns:

| Variant | Status | When |
| --- | --- | --- |
| `MissingAbility(ability)` | `403` | The token lacks an ability the route needs. `ability` names it |
| `NoToken` | `401` | The route checks abilities, but the request didn't authenticate with a token |

The framework renders both as JSON for a request that expects JSON, and as an error page for a browser. To render them your own way, register a renderer for `ApiTokenError` with `with_errors`, as the framework's `errors.md` guide shows. `ApiTokenError` is `#[non_exhaustive]`, so a `match` on it needs a `_` arm.

Tests check the variant with `assert_error_where`, as [Testing](testing.md#testing-abilities) shows.
