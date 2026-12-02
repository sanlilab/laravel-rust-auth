# Installation and Configuration

- [Introduction](#introduction)
- [Installation](#installation)
    - [Your user type](#your-user-type)
    - [Registering the provider and the guard](#registering-the-provider-and-the-guard)
    - [Running the migration](#running-the-migration)
- [Configuration](#configuration)
    - [Checks at boot](#checks-at-boot)
    - [Overriding configuration in code](#overriding-configuration-in-code)
- [Cargo features](#cargo-features)

<a name="introduction"></a>
## Introduction

`laravel-api-tokens` gives your users personal access tokens, the way Laravel Sanctum does in PHP. A user creates one token per device or integration, such as a CLI or a CI job, and the client sends it in the `Authorization: Bearer` header. Each token has a name, a list of [abilities](abilities.md), an optional expiry, and the time it was last used, and the user can revoke it at any time.

The database keeps only the SHA-256 hash of each token's secret. The plain-text token exists once, in the value `create_token` returns, so your application must show it to the user right away. [Issuing and Revoking Tokens](tokens.md) covers what is stored and how.

The crate plugs into the framework's stateless authentication: `ApiTokens<User>` is a request guard for `Authenticate::via`. Read the framework's `authentication.md` guide first, especially its Stateless authentication section.

<a name="installation"></a>
## Installation

Add the crate to your application:

```shell
cargo add laravel-api-tokens
```

Then implement `HasApiTokens` for your user model, register the service provider and one guard per user type in `src/app.rs`, and run the migration.

<a name="your-user-type"></a>
### Your user type

`HasApiTokens` extends the framework's `Authenticatable`. It needs a name for the user type and a way to load a user by key:

```rust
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
#     pub suspended: bool,
# }
use laravel_api_tokens::HasApiTokens;

impl HasApiTokens for User {
    const TOKENABLE_TYPE: &'static str = "user";

    async fn find_for_api_token(id: i64) -> laravel::Result<Option<Self>> {
        Ok(Self::find(id).await?.filter(|user| !user.suspended))
    }
}
# }
```

`TOKENABLE_TYPE` is stored with every token. A guard for one user type accepts only tokens stored with that type's name, so every user type that owns tokens needs a name of its own. Two types that share a name would let a token for user 1 of one type authenticate user 1 of the other. The trait gives the constant no default, so you can't forget it. [Several user types](authentication.md#several-user-types) shows a second type.

`find_for_api_token` loads the user a token belongs to on every request. Return `None` to keep a user out, such as the suspended account above: their tokens stop working until the method returns them again, and the tokens stay in the table.

The user's key may be an integer, a UUID, a ULID, or a string. The table stores it as text in `tokenable_id`, so every key type shares one table.

<a name="registering-the-provider-and-the-guard"></a>
### Registering the provider and the guard

Register `ApiTokensServiceProvider` once, and an `ApiTokens` guard for each user type that owns tokens:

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

The provider registers the [configuration](#configuration), the `personal_access_tokens` migration, and the [`api-tokens:prune-expired`](pruning.md) command. It doesn't register a guard, because the guard's type names your user type. `Authenticate::via::<ApiTokens<User>>()` resolves the guard from the service container on each request, so a route behind it fails with a server error until you register the guard with `app.instance`.

<a name="running-the-migration"></a>
### Running the migration

Once the provider is registered, run the migrations to create the `personal_access_tokens` table:

```shell
laravel migrate
```

| Column | Holds |
| --- | --- |
| `id` | The token's key, which is also the part of the plain-text token before the `\|` |
| `tokenable_type` | The owner's `TOKENABLE_TYPE` |
| `tokenable_id` | The owner's key, as text |
| `name` | The name the user gave the token |
| `token` | The SHA-256 hash of the secret, 64 hex characters, with a unique index |
| `abilities` | The abilities, as a JSON array |
| `last_used_at` | When a request last authenticated with the token |
| `expires_at` | When the token stops working, or `NULL` for never. Indexed, for pruning |
| `created_at`, `updated_at` | Timestamps |

An index on `tokenable_type` and `tokenable_id` serves the lookups of a user's tokens. Every user type shares this one table, so register the provider once however many user types you have.

<a name="configuration"></a>
## Configuration

The crate reads these environment variables into the `ApiTokensConfig` section:

| Variable | Field | Means | Default |
| --- | --- | --- | --- |
| `API_TOKENS_EXPIRATION` | `expiration_minutes` | Minutes until a new token expires. `0` means a new token never expires unless it sets its own expiry | `0` |
| `API_TOKENS_PREFIX` | `prefix` | Text put before every new token, such as `acme_` | empty |

`API_TOKENS_EXPIRATION` applies when a token is created: it sets that token's `expires_at`. Changing the variable later doesn't change the tokens that already exist. A token may set its own expiry instead, as [Expiry](tokens.md#expiry) shows.

A prefix lets a secret scanner recognize your tokens when one leaks into a repository or a log, through a pattern that matches the prefix. The guard still accepts tokens issued before you set a prefix, because a token without the prefix parses as it is. Changing a prefix that was already set breaks the tokens issued with the old one: the guard no longer strips the old prefix, so the token's key doesn't parse, and those clients get a `401`.

<a name="checks-at-boot"></a>
### Checks at boot

The provider checks the configuration when the application boots, so a bad setting stops a deployment instead of failing every token you create. When `API_TOKENS_EXPIRATION` is so large that no expiry date can be computed from it, such as `99999999999` minutes, booting fails with an error that names the variable.

<a name="overriding-configuration-in-code"></a>
### Overriding configuration in code

`ApiTokensServiceProvider` registers the section from the environment before your application's own configuration runs, so you can change a field in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_api_tokens::{ApiTokensConfig, ApiTokensServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(ApiTokensServiceProvider);
    })
    .with_config(|config, _| {
        let tokens = config.section_mut::<ApiTokensConfig>();
        tokens.prefix = "acme_".to_owned();
        tokens.expiration_minutes = 60 * 24 * 90;
    });
```

Read the section anywhere with `laravel::config().section::<ApiTokensConfig>()`, or take a `Section<ApiTokensConfig>` argument in a handler.

<a name="cargo-features"></a>
## Cargo features

An application needs none of these: its own `laravel-rust` database driver feature is enough. They exist so the crate builds on its own, because `laravel-rust` 0.1 doesn't compile with its `database` feature unless a driver is enabled too.

| Feature | Enables |
| --- | --- |
| `database-sqlite` | `laravel-rust/database-sqlite` |
| `database-postgres` | `laravel-rust/database-postgres` |
| `database-mysql` | `laravel-rust/database-mysql` |

The table and the queries work on SQLite, PostgreSQL, MySQL, and MariaDB.
