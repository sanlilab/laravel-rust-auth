# laravel-rust-auth

Community authentication packages for Laravel for Rust (`laravel-rust`, pinned 0.1.x). A Cargo workspace; every crate under `crates/` is published on its own.

- `crates/laravel-two-factor`: TOTP two-factor authentication with recovery codes (built on `totp-rs`).
- `crates/laravel-passkeys`: passwordless login with passkeys (built on `webauthn-rs`).
- `crates/laravel-api-tokens`: hashed, scoped, expiring API tokens (`RequestGuard`).

## Read before writing code

- Framework docs for the installed version: `~/.cargo/registry/src/index.crates.io-*/laravel-rust-<version>/docs/`. Start with `packages.md`, `authentication.md`, `authorization.md`, `middleware.md`, `session.md`, `migrations.md`, `models.md`, `testing.md`.
- Never guess a framework API from PHP Laravel or from another Rust framework. Read the docs, then the framework source.

## Skills

Load a skill before the work it covers, not after. They live in `.agents/skills/`.

| When | Skill |
|---|---|
| Any Rust code | `rust-modern` |
| Anything `pub`, an error type, rustdoc | `rust-library-api` |
| `async`, locks, timeouts, retries, outbound calls | `rust-async-library` |
| Tests | `rust-library-testing` |
| `Cargo.toml`, dependencies, features, lints | `rust-crate-packaging` |
| Before reporting work as done | `rust-senior-review` |
| General Rust reference | `rust-best-practices` |
| Framework APIs | `writing-laravel-rust-apps`, `auth-and-authorization`, `database-and-models`, `validation-and-input`, `testing-laravel-rust-apps`, `inertia-frontend` |

The Rust skills are maintained in one place and synced here. Do not edit them in this repository. Raise a disagreement in your handoff.

## Shape: it should feel like a first-party Laravel package

- One service provider per crate; configuration through env-backed `#[derive(Section)]` structs with sensible defaults; migrations registered through the provider.
- A crate is a library first: plain public functions an application calls from its own handlers. It registers no routes and knows no URLs. Optional thin handlers in a `handlers` module wrap those functions, and the application serves them at paths it chooses. Security rules live in the functions, so they hold whichever handler calls them.
- The app keeps control: it registers guards, owns its `User` model, and can override every default (views, routes, messages, config).
- Small, expressive public API with domain names (`two_factor::enable`, `user.create_token(..)`, `token.can(..)`). Hide internals behind `pub(crate)`.
- Match the framework's own style: read sibling framework crates (e.g. `laravel-rust-http`, `laravel-rust-notifications`) and copy their conventions for errors, builders, testing fakes, and docs.

## Rules specific to this repository

- The minimum Rust version always equals `laravel-rust`'s `rust-version`, currently 1.99. It changes only when `laravel-rust` changes its own.
- Secrets: compare in constant time (`subtle`), store only hashes of tokens and recovery codes, zeroize secrets in memory where practical, rate-limit every verification endpoint, never log a secret.
- Errors map into `laravel::Error` at the framework boundary.
- Comments only for a non-obvious *why*.
- Each crate ships its guides in `docs/` and an agent skill in `skills/<crate>/`, both listed in its `include`. A change to a public item, a limit, an error, a route, or a variable changes the guide that documents it in the same commit. `lib.rs` includes every guide under `cfg(doctest)`, so the guides' Rust blocks must compile; tag other blocks `shell`, `json`, `ts`, or `html`.

## Tests

- HTTP feature tests through the framework's test app (`#[laravel::test]`, `app.get/post`), real database via the framework's test setup, subsystem fakes. Test behavior, not internals. No network calls.

## Done means

1. `sh .agents/skills/rust-crate-packaging/scripts/check.sh` prints `all gates passed`.
2. The `rust-senior-review` pass is done and its findings are in your report.

## Git

Small logical commits. No attribution trailers. Never push or publish. The maintainer does.
