# laravel-rust-auth

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Community authentication packages for [Laravel for Rust](https://github.com/laravel/rust-framework):

- [`laravel-two-factor`](crates/laravel-two-factor): TOTP two-factor authentication with recovery codes
- [`laravel-passkeys`](crates/laravel-passkeys): passwordless login with passkeys (WebAuthn)
- [`laravel-api-tokens`](crates/laravel-api-tokens): hashed, scoped, expiring API tokens

Work in progress.

Each crate's README covers installation and an example, and links the crate's guides. The guides live in the crate's `docs/` directory and ship in the published package, so an application reads the guides that match the version in its `Cargo.lock`, offline.

## Agent skills

Each crate also ships an [Agent Skill](https://agentskills.io) for coding agents that work in an application using it. The skill points the agent at the installed crate's guides and lists the rules agents most often get wrong. Install the skills for the crates you use:

```shell
npx skills add sanlilab/laravel-rust-auth --skill laravel-two-factor
npx skills add sanlilab/laravel-rust-auth --skill laravel-passkeys
npx skills add sanlilab/laravel-rust-auth --skill laravel-api-tokens
```

The skills live in `crates/<crate>/skills/<crate>/`, and `skills.sh.json` points the CLI there.

## Running the tests

```shell
cargo test --workspace --all-features
```

The tests use an in-memory SQLite database. To run them against PostgreSQL or MySQL, name a database
in `TEST_DATABASE_URL`. Each test borrows a numbered copy of it, such as `auth_tests_unit_1`, so the
user needs permission to create databases:

```shell
TEST_DATABASE_URL=postgres://postgres@127.0.0.1/auth_tests cargo test --workspace --all-features
TEST_DATABASE_URL=mysql://root@127.0.0.1/auth_tests cargo test --workspace --all-features
```

Every gate runs with one command from the workspace root: format, Clippy with warnings denied, the tests on stable and on the MSRV, docs with warnings denied, a check of each crate alone, and, when `cargo-deny` is installed, `cargo deny check` against `deny.toml`:

```shell
sh .agents/skills/rust-crate-packaging/scripts/check.sh
```

`lib.rs` includes each guide in `docs/` under `cfg(doctest)`, so the guides' Rust examples compile with the tests.
