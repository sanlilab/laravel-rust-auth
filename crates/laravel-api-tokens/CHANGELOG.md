# Changelog

Notable changes to `laravel-api-tokens`. A `0.y.z` release bumps `y` for a breaking change and `z` otherwise.

## 0.5.0 (2026-12-25)

### Breaking

- Requires `laravel-rust` 0.5. An application on `laravel-rust` 0.4 stays on `laravel-api-tokens` 0.4.

No public item, migration, route or variable changes.

## 0.4.0 (2026-12-25)

### Breaking

- Requires `laravel-rust` 0.4. An application on `laravel-rust` 0.3 stays on `laravel-api-tokens` 0.3.
- `ApiTokens::user`, the `RequestGuard` method, takes `&mut Request`, as the framework's trait now does. Only code that calls the guard itself changes.

### Changed

- The abilities guide authenticates a route that takes a token or the session with the framework's new `Authenticate::via::<ApiTokens<User>>().or_session()`.

No migration, route or variable changes.

## 0.3.0 (2026-12-14)

### Breaking

- Requires `laravel-rust` 0.3. An application on `laravel-rust` 0.2 stays on `laravel-api-tokens` 0.2.

No public item, migration, route or variable changes.

## 0.2.0 (2026-12-06)

### Breaking

- Requires `laravel-rust` 0.2. An application on `laravel-rust` 0.1 stays on `laravel-api-tokens` 0.1.

No public item, migration, route or variable changes.

## 0.1.0 (2026-12-03)

The first release.

- `HasApiTokens` gives a user model `create_token(name, abilities)`, with `expires_in`, `expires_at` and `never_expires`, as well as `tokens()`, `revoke_token(id)` and `revoke_tokens()`. `revoke_token` answers `404` for a key that isn't one of the user's tokens. Each user type names itself with `TOKENABLE_TYPE`, which has no default, and loads its users with `find_for_api_token`.
- A token reads `{prefix}{id}|{secret}`. The database keeps only the SHA-256 hash of its 40-character secret, compared in constant time. The plain text is shown once in `NewAccessToken`, is wiped from memory when dropped, and never appears in `Debug` output.
- `ApiTokens<U>` is a request guard for `Authenticate::via`. It reads the `Authorization: Bearer` header, accepts only unexpired tokens of its own user type, records `last_used_at`, and makes the token available to `AccessToken::current()`. An application registers one per user type as a service.
- The `Abilities::all` and `Abilities::any` middleware answer `401` to a request without a token, a session-authenticated one included, and `403` with `ApiTokenError::MissingAbility` to a token without the abilities. An empty list of abilities doesn't compile.
- `ApiTokensServiceProvider` registers `API_TOKENS_EXPIRATION` and `API_TOKENS_PREFIX`, the `personal_access_tokens` migration, and the `api-tokens:prune-expired --hours=24` command. The application doesn't boot when `API_TOKENS_EXPIRATION` can't be turned into an expiry date.
- Guides in `docs/`, shipped in the crate so they match the installed version: installation and configuration, issuing and revoking tokens, authenticating requests, token abilities, pruning expired tokens, and testing. Their Rust examples compile as doctests.
- An Agent Skill in `skills/laravel-api-tokens/`, also shipped in the crate, that points coding agents at the installed guides with `scripts/docs-path.sh`. Install it with `npx skills add sanlilab/laravel-rust-auth --skill laravel-api-tokens`.
