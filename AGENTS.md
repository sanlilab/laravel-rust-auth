# laravel-rust-auth

Community authentication packages for Laravel for Rust (`laravel-rust`, pinned 0.1.x). A Cargo workspace; every crate under `crates/` is published on its own.

- `crates/laravel-two-factor`: TOTP two-factor authentication with recovery codes (built on `totp-rs`).
- `crates/laravel-passkeys`: passwordless login with passkeys (built on `webauthn-rs`).
- `crates/laravel-api-tokens`: hashed, scoped, expiring API tokens (`RequestGuard`).

## Read before writing code

- Framework docs for the installed version: `~/.cargo/registry/src/index.crates.io-*/laravel-rust-<version>/docs/`. Start with `packages.md`, `authentication.md`, `authorization.md`, `middleware.md`, `session.md`, `migrations.md`, `models.md`, `testing.md`. Never guess APIs from PHP Laravel or other Rust frameworks.
- Skills in `.agents/skills/`: `writing-laravel-rust-apps`, `auth-and-authorization`, `database-and-models`, `validation-and-input`, `testing-laravel-rust-apps`, `inertia-frontend` (framework), and `rust-best-practices`, `rust-patterns`, `rust-async-patterns`, `rust-testing` (Rust). Load the relevant ones before each area.

## Shape: it should feel like a first-party Laravel package

- One service provider per crate; configuration through env-backed `#[derive(Section)]` structs with sensible defaults; migrations registered through the provider; routes opt-in from the app (e.g. `route.passkeys()`), never forced.
- The app keeps control: it registers guards, owns its `User` model, and can override every default (views, routes, messages, config).
- Small, expressive public API with domain names (`two_factor::enable`, `user.create_token(..)`, `token.can(..)`). Hide internals behind `pub(crate)`.
- Match the framework's own style: read sibling framework crates (e.g. `laravel-rust-http`, `laravel-rust-notifications`) and copy their conventions for errors, builders, testing fakes, and docs.

## Rust standards (Rust 2024 edition, stable toolchain, December 2026)

- Idiomatic, direct code: short cohesive functions, shallow modules by domain, no speculative traits, repositories, or wrapper layers.
- Errors: `thiserror` enums at crate boundaries, map into `laravel::Error`; no `unwrap`/`expect` outside tests; no panics on user input.
- Types encode rules: newtypes for secrets and IDs, enums for states, `#[non_exhaustive]` on public enums/structs that may grow.
- Security: constant-time comparison for secrets (`subtle`), store only hashes of tokens and recovery codes, zeroize secrets in memory where practical, rate-limit verification endpoints, never log secrets.
- Async: tokio only, no blocking in async paths (`spawn_blocking` for CPU-heavy work).
- Dependencies: popular, actively maintained crates only; exact versions at least two weeks old; shared in `[workspace.dependencies]`; minimal feature sets.
- Comments only for a non-obvious *why*. Public items get rustdoc with a short example.
- Lints: `[workspace.lints]` with `rust.unsafe_code = "forbid"`, `clippy.pedantic = "warn"` (allow noisy ones deliberately), `clippy.unwrap_used = "deny"`.

## Modern Rust (December 2026, MSRV = laravel-rust's)

These rules win where a skill in `.agents/skills/` shows older idioms (some examples there predate current stable Rust).

- Minimum Rust version is always the same as `laravel-rust`'s `rust-version` (currently 1.99, edition 2024). Set it in `[workspace.package]`, inherit it in every crate, and bump it only when `laravel-rust` bumps. Do not use language or std features newer than that version, and do not pick dependency versions whose own `rust-version` is higher.
- Native `async fn` in traits and `impl Trait` in return position; do not add `async-trait`. Use `AsyncFn*` bounds and async closures (`async || ..`) instead of `Fn() -> impl Future` / boxed futures.
- `let` chains (`if let Some(x) = a && let Ok(y) = b(x) && cond`) instead of nested `if let`.
- `std::sync::LazyLock` / `OnceLock` instead of `lazy_static` or `once_cell`.
- `#[expect(lint, reason = "..")]` instead of `#[allow]` when silencing a lint, so stale silences fail.
- Libraries use `thiserror`, never `anyhow`, in public APIs. Enable only the tokio features you use, never `full`.
- Prefer `core::error::Error`, `Option::is_none_or`, `slice::chunk_by`, `iter::repeat_n` and other recently stabilized std APIs over hand-rolled equivalents or helper crates.
- No `#![feature]`, no nightly. Clippy must be clean on current stable, and the workspace must build and test on the MSRV toolchain.

## Tests

- HTTP feature tests through the framework's test app (`#[laravel::test]`, `app.get/post`), real database via the framework's test setup, subsystem fakes. Test behavior, not internals. No network calls.

## Checks (all must pass)

`cargo fmt --check` · `cargo clippy --workspace --all-targets --all-features -- -D warnings` · `cargo test --workspace --all-features` · `cargo doc --workspace --no-deps` without warnings · `cargo +1.99 test --workspace --all-features` (MSRV).

## Git

Small logical commits. No attribution trailers. Never push or publish; the maintainer does.
