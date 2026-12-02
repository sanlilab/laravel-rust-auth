# laravel-api-tokens

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Hashed, scoped, expiring API tokens for [Laravel for Rust](https://github.com/laravel/rust-framework).

Users create personal access tokens, one per device or integration. The plain-text token is shown
once; the database keeps only its SHA-256 hash, compared in constant time. Each token carries a list
of abilities, an optional expiry, and the time it was last used, and can be revoked at any time.

## Installing

```shell
cargo add laravel-api-tokens
```

Implement `HasApiTokens` for your user model, then register the provider and the `ApiTokens` guard
for your user type in `src/app.rs`. The provider adds the `personal_access_tokens` migration and
the `API_TOKENS_*` configuration. The framework resolves request guards from the service container,
so the guard is a service:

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

Every user type that owns tokens shares the table. For a second type, such as `Admin`, implement
`HasApiTokens` with its own `TOKENABLE_TYPE` and add `app.instance(ApiTokens::<Admin>::new())`; a
guard accepts only tokens of its own type.

Once the provider is registered, run its migrations to create the `personal_access_tokens` table:

```shell
laravel migrate
```

`find_for_api_token` is where you keep users out, such as suspended accounts: return `None` and
their tokens stop working.

## Issuing tokens

`create_token` takes a name and the abilities the token may perform (`*` allows everything).
Hand the plain text to the user right away, because it can't be read again:

```rust,no_run
use laravel::time::ToSpan;
use laravel_api_tokens::HasApiTokens;

# async fn issue<U: HasApiTokens>(user: &U) -> laravel::Result<String> {
let token = user
    .create_token("deploy-bot", ["servers:read", "servers:deploy"])
    .expires_in(30.days())
    .await?;

Ok(token.plain_text.as_str().to_owned())
# }
```

List a user's tokens with `user.tokens()`, revoke them all with `user.revoke_tokens()`, and revoke
one by its key with `user.revoke_token(id)`. A key that isn't one of the user's tokens is a `404`,
so a settings page can pass the key straight from the request without letting one user revoke
another's token. `token.revoke()` revokes a token you've already loaded.

## Protecting routes

`ApiTokens<User>` reads the `Authorization: Bearer` header. `Abilities` rejects tokens that lack
an ability with a `403`, and requests that didn't authenticate with a token with a `401`:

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
use laravel::auth::{Authenticate, Authenticated};
use laravel::prelude::*;
use laravel_api_tokens::{Abilities, AccessToken, ApiTokens};

pub fn routes(route: &mut Router) {
    route.middleware(Authenticate::via::<ApiTokens<User>>()).group(|route| {
        route.get("/servers", servers).middleware(Abilities::all(["servers:read"]));
        route.post("/deploys", deploy).middleware(Abilities::any(["servers:deploy", "servers:admin"]));
    });
}

async fn servers(Authenticated(user): Authenticated<User>) -> String {
    format!("Servers of {}", user.email)
}

async fn deploy() -> laravel::Result<&'static str> {
    let token = AccessToken::current().or_abort(401)?;
    laravel::abort_if(token.cant("servers:deploy") && token.cant("servers:admin"), 403)?;

    Ok("Deploying")
}
```

A token authenticates its owner while it exists, hasn't expired, and belongs to the guard's user
type (`HasApiTokens::TOKENABLE_TYPE`). Every use records `last_used_at`.

Abilities belong to tokens. A request that the session authenticated, such as one from your own
frontend, has no token, so `Abilities` answers it with a `401` even when the user is logged in.
Sanctum differs here: its guard also authenticates first-party session requests, and such a request
holds every ability. To serve logged-in users on a route that also takes tokens, leave `Abilities`
off it and check `AccessToken::current()` in the handler, which is `None` for a session request.

## Pruning expired tokens

Expired tokens stay in the table until you delete them. `api-tokens:prune-expired` deletes the
tokens that expired more than 24 hours ago, or as many hours as `--hours` says. Schedule it:

```rust,no_run
use laravel::config::Config;
use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, _config: &Config) {
    schedule.command("api-tokens:prune-expired --hours=24").daily();
}
```

## Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `API_TOKENS_EXPIRATION` | `0` | Minutes until a new token expires; `0` means tokens don't expire unless created with `expires_in` or `expires_at` |
| `API_TOKENS_PREFIX` | empty | Text put before every new token, such as `acme_`, so secret scanners can spot leaked tokens |

Override either in `src/app.rs` with `config.section_mut::<ApiTokensConfig>()`.

## Cargo features

An application needs none of these: its own `laravel-rust` database driver feature is enough. They
exist so the crate builds on its own, because `laravel-rust` 0.1 doesn't compile with its `database`
feature unless a driver is enabled too. For the same reason the workspace's feature check skips the
driverless combinations through `.cargo/hack-flags`.

| Feature | Enables |
| --- | --- |
| `database-sqlite` | `laravel-rust/database-sqlite` |
| `database-postgres` | `laravel-rust/database-postgres` |
| `database-mysql` | `laravel-rust/database-mysql` |

## Testing your routes

`acting_as` logs a user in without a token, so routes behind `Abilities` answer `401`. Create a
real token in the test and send it with `.token(..)` instead:

```rust,no_run
# use laravel::testing::prelude::*;
# use laravel_api_tokens::HasApiTokens;
# async fn test<U: HasApiTokens>(app: Application, user: U) -> laravel::Result<()> {
let token = user.create_token("test", ["servers:read"]).await?;

app.get("/api/servers").token(token.plain_text.as_str()).await.assert_ok();
# Ok(())
# }
```

## License

MIT
