# laravel-api-tokens

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Hashed, scoped, expiring API tokens for [Laravel for Rust](https://github.com/laravel/rust-framework), like Laravel Sanctum's personal access tokens.

Users create one token per device or integration. The plain-text token is shown once; the database keeps only the SHA-256 hash of its secret, compared in constant time. Each token carries a list of abilities, an optional expiry, and the time it was last used, and can be revoked at any time. `ApiTokens<User>` is a request guard for the framework's `Authenticate::via`.

## Installation

```shell
cargo add laravel-api-tokens
```

Implement `HasApiTokens` for your user model, register the provider once, and register a guard for each user type that owns tokens:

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
use laravel_api_tokens::HasApiTokens;

impl HasApiTokens for User {
    const TOKENABLE_TYPE: &'static str = "user";

    async fn find_for_api_token(id: i64) -> laravel::Result<Option<Self>> {
        Self::find(id).await
    }
}
# }
# use app::User;
use laravel::Application;
use laravel_api_tokens::{ApiTokens, ApiTokensServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(ApiTokensServiceProvider);
    })
    .with_services(|app| {
        app.instance(ApiTokens::<User>::new());
    });
```

Then run `laravel migrate` to create the `personal_access_tokens` table.

## Example

A logged-in user creates a token, and a client calls the API with it:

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
use laravel_api_tokens::{Abilities, ApiTokens, HasApiTokens};

// On the settings page. Show the plain text now: it can't be read again.
pub async fn create_token(Authenticated(user): Authenticated<User>) -> laravel::Result<String> {
    let token = user
        .create_token("deploy-bot", ["servers:read", "servers:deploy"])
        .expires_in(30.days())
        .await?;

    Ok(token.plain_text.as_str().to_owned())
}

// In `src/routes/api.rs`. Clients send `Authorization: Bearer <token>`.
pub fn routes(route: &mut Router) {
    route.middleware(Authenticate::via::<ApiTokens<User>>()).group(|route| {
        route.get("/servers", servers).middleware(Abilities::all(["servers:read"]));
    });
}

async fn servers(Authenticated(user): Authenticated<User>) -> String {
    format!("Servers of {}", user.email)
}
```

A token without `servers:read` gets a `403`. A request the session authenticated has no token, so `Abilities` answers it with a `401`, unlike Sanctum.

## Documentation

The guides cover every option, error, and limit. They ship inside the crate, in its `docs/` directory, so the copy in your Cargo registry matches the version in your `Cargo.lock`.

- [Installation and Configuration](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-api-tokens/docs/installation.md): your user type, the guard per user type, the table, and the `API_TOKENS_*` variables.
- [Issuing and Revoking Tokens](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-api-tokens/docs/tokens.md): creating tokens, the plain text, what is stored, expiry, listing, and revoking.
- [Authenticating Requests](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-api-tokens/docs/authentication.md): the guard, when a token authenticates, several user types, and throttling.
- [Token Abilities](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-api-tokens/docs/abilities.md): the `Abilities` middleware, `AccessToken::current()`, session requests, and errors.
- [Pruning Expired Tokens](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-api-tokens/docs/pruning.md): the `api-tokens:prune-expired` command and its schedule.
- [Testing](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-api-tokens/docs/testing.md): sending tokens in tests, abilities, expiry, and pruning.

## Agent skill

The crate also ships an [Agent Skill](https://agentskills.io) that points coding agents at the guides for your installed version and lists the rules they most often get wrong. Install it into your application with:

```shell
npx skills add sanlilab/laravel-rust-auth --skill laravel-api-tokens
```

## License

MIT
