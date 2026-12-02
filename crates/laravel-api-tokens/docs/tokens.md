# Issuing and Revoking Tokens

- [Introduction](#introduction)
- [Creating tokens](#creating-tokens)
    - [The plain-text token](#the-plain-text-token)
    - [What the database stores](#what-the-database-stores)
    - [Expiry](#expiry)
- [Listing a user's tokens](#listing-a-users-tokens)
- [Revoking tokens](#revoking-tokens)
- [Finding a token by its plain text](#finding-a-token-by-its-plain-text)

<a name="introduction"></a>
## Introduction

A user creates tokens from a page in your application, usually a settings page where they're logged in with the session. Each token gets a name, such as the device or integration it's for, and the [abilities](abilities.md) it may perform. The user copies the plain-text token into the client once, and from then on the client sends it with every request.

The examples on this page are handlers for a settings page. They use a `User` model that implements `HasApiTokens`, as [Installation](installation.md#your-user-type) shows.

<a name="creating-tokens"></a>
## Creating tokens

`create_token` takes a name and the abilities, and returns a `PendingToken`. Await it to store the token. The result is a `NewAccessToken`, which holds the stored `PersonalAccessToken` in `token` and the plain text in `plain_text`:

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
use laravel::prelude::*;
use laravel_api_tokens::HasApiTokens;

#[laravel::input]
#[validate(authenticated)]
pub struct NewToken {
    #[validate(required, max_length(255))]
    name: String,
    #[serde(default)]
    abilities: Vec<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewToken>,
) -> laravel::Result<Json<serde_json::Value>> {
    let token = user
        .create_token(form.name, form.abilities)
        .expires_in(90.days())
        .await?;

    Ok(Json(serde_json::json!({
        "id": token.token.id,
        "token": token.plain_text.as_str(),
    })))
}
```

The abilities are any strings your application chooses, such as `servers:read`. `["*"]` allows every ability, and an empty list allows none: the token still authenticates its owner, but every route that [checks an ability](abilities.md) refuses it.

A `PendingToken` does nothing until you await it. The compiler warns when you don't.

<a name="the-plain-text-token"></a>
### The plain-text token

A plain-text token reads `{prefix}{id}|{secret}`, such as `acme_42|Xq9...`:

- `prefix` is `API_TOKENS_PREFIX`, empty by default.
- `id` is the token's key in the `personal_access_tokens` table.
- `secret` is 40 random letters and digits from the operating system's random number generator.

The plain text exists only in the `NewAccessToken` that `create_token` returns. Hand it to the user in the response that created it, and tell them to copy it now: no later request can read it again. If the user loses it, they create a new token and revoke the old one.

The crate keeps the plain text from leaking where it can:

- `NewAccessToken` is `#[must_use]`, so dropping it unread is a compiler warning.
- `PlainTextToken` wipes its memory when dropped, and its `Debug` output is `PlainTextToken([redacted])`. Formatting a `NewAccessToken` with `{:?}` doesn't print the plain text either.
- Read the text with `token.plain_text.as_str()`. A `String` you copy it into is yours to keep out of logs, error messages, and the session.

Never log a plain-text token, store it, or put it in a URL. Anyone who holds it can act as the user, with the token's abilities, until it expires or is revoked.

<a name="what-the-database-stores"></a>
### What the database stores

The `token` column holds the SHA-256 hash of the secret, as 64 hex characters, never the secret itself. When a request presents a token, the guard loads the row by the `id` in the token, hashes the presented secret, and compares the two hashes in constant time, so the comparison doesn't leak how much of a guess was right. A copy of the database lets nobody authenticate, because the secret can't be recovered from its hash.

The hash has no salt and no work factor, unlike a password hash. It doesn't need them: the secret is 40 random characters, so nobody can guess it or look it up, and hashing stays fast enough to run on every request.

<a name="expiry"></a>
### Expiry

A new token expires `API_TOKENS_EXPIRATION` minutes after it's created, or never when that's `0`, the default. A token may choose its own expiry instead:

```rust
use laravel::prelude::*;
use laravel_api_tokens::HasApiTokens;

async fn issue<U: HasApiTokens>(user: &U) -> laravel::Result<()> {
    // Expires 30 days from now.
    let ci = user.create_token("ci", ["deploy"]).expires_in(30.days()).await?;

    // Expires at the end of the year.
    let end_of_year = "2026-12-31T23:59:59Z".parse()?;
    let audit = user.create_token("audit", ["reports:read"]).expires_at(end_of_year).await?;

    // Never expires, even when `API_TOKENS_EXPIRATION` is set.
    let backup = user.create_token("backup", ["*"]).never_expires().await?;

    # let _ = (ci, audit, backup);
    Ok(())
}
```

The guard rejects a token from the moment `expires_at` passes. `token.is_expired()` tells you whether a token you loaded has expired, such as to mark it on the settings page. An expired token stays in the table until you [prune it](pruning.md).

<a name="listing-a-users-tokens"></a>
## Listing a user's tokens

`user.tokens()` returns the user's tokens, newest first. A `PersonalAccessToken` has these public fields:

| Field | Type | Holds |
| --- | --- | --- |
| `id` | `i64` | The token's key, for revoking it |
| `tokenable_type` | `String` | The owner's `TOKENABLE_TYPE` |
| `tokenable_id` | `String` | The owner's key, as text |
| `name` | `String` | The name the user gave it |
| `abilities` | `db::Json<Vec<String>>` | Its abilities. `token.abilities.0` is the list |
| `last_used_at` | `Option<Timestamp>` | When a request last authenticated with it |
| `expires_at` | `Option<Timestamp>` | When it stops working, if ever |
| `created_at`, `updated_at` | `Timestamp` | Timestamps |

The hash is private and left out when a token serializes, so a list of tokens can go straight into a response:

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
use laravel::prelude::*;
use laravel_api_tokens::{HasApiTokens, PersonalAccessToken};

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Vec<PersonalAccessToken>>> {
    Ok(Json(user.tokens().await?))
}
```

`tokens()` returns only the tokens of the user's own type and key.

<a name="revoking-tokens"></a>
## Revoking tokens

Revoking a token deletes its row, so the next request that presents it gets a `401`. There are three ways:

- `user.revoke_token(id)` revokes one of the user's tokens by its key. A key that isn't one of the user's tokens fails with a `404`, so a handler can pass the key straight from the URL without letting one user revoke another's token.
- `user.revoke_tokens()` revokes every token the user owns and returns how many there were. Use it when the user changes their password, or when you suspend them.
- `token.revoke()` revokes a `PersonalAccessToken` you've already loaded. It consumes the value.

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
use laravel_api_tokens::HasApiTokens;

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    user.revoke_token(id).await?;

    Ok(Redirect::back())
}

pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.delete("/settings/tokens/{token}", destroy);
    });
}
```

A request that is already past the guard when you revoke its token finishes normally. Revoking stops the requests that start after it.

To let a client revoke the token it's calling with, such as a CLI's `logout` command, read the token's key from [`AccessToken::current()`](abilities.md#checking-abilities-in-a-handler) and pass it to `revoke_token`.

<a name="finding-a-token-by-its-plain-text"></a>
## Finding a token by its plain text

`PersonalAccessToken::find_by_plain_text(text)` returns the stored token whose key and secret match the plain text, with or without the configured prefix, or `None`. It's meant for code that authenticates outside a route, such as a WebSocket handshake.

It checks only the secret. It doesn't check the token's expiry or its user type, and it doesn't load the user or record `last_used_at`. The [`ApiTokens` guard](authentication.md#when-a-token-authenticates) does all of that, so prefer it whenever a route can use it, and check `is_expired()` and `tokenable_type` yourself when it can't.
