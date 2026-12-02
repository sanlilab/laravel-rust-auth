---
name: rust-crate-packaging
description: Set up and maintain the Cargo side of a published Rust workspace. Use when creating a crate, editing any Cargo.toml, adding, updating or removing a dependency, defining a feature, configuring lints, and before reporting work as done or preparing a release. Holds the canonical lint tables, the dependency version policy, the manifest template and the gate script every change must pass.
---

# Packaging a published workspace

Users judge a crate by its manifest before they read a line of code: what it pulls in, which Rust it needs, whether it builds clean. Most rules here are files and scripts so they hold without anyone remembering them.

## Files that carry the rules

| File in the repository | Source in this skill | What it enforces |
|---|---|---|
| `[workspace.lints]` in the root `Cargo.toml` | [assets/lints.toml](assets/lints.toml) | The lint baseline. Copy it verbatim |
| `clippy.toml` | [assets/clippy.toml](assets/clippy.toml) | `unwrap`, `expect`, `panic!`, `dbg!` and printing are allowed in tests only |
| `rustfmt.toml` | [assets/rustfmt.toml](assets/rustfmt.toml) | Same width as `laravel-rust` |
| `.cargo/config.toml` | [assets/cargo-config.toml](assets/cargo-config.toml) | Dependency versions must be two weeks old before the resolver picks them |
| `deny.toml` | [assets/deny.toml](assets/deny.toml) | Known vulnerabilities, unmaintained crates and non-permissive licenses fail the gate when `cargo-deny` is installed. An advisory is ignored only by id, with the reason it does not apply |
| `Cargo.lock` | committed | The exact versions the tests ran against |

Run every gate with one command from the workspace root:

```sh
sh .agents/skills/rust-crate-packaging/scripts/check.sh
```

It runs format, Clippy with warnings denied, tests, docs with warnings denied, the tests again on the MSRV toolchain, and a check of each crate alone. Work is not done until it prints `all gates passed`.

When a lint is wrong for one item, silence it there with `#[expect(lint, reason = "...")]`. When it seems wrong for the whole workspace, keep the table as it is and raise it in your handoff. The table changes in the skill's source so that repositories do not drift apart.

## Manifests

The workspace root owns everything shared:

```toml
[workspace]
resolver = "3"
members = ["crates/*"]

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.99" # always equal to laravel-rust's
license = "MIT"
repository = "https://github.com/owner/repo"

[workspace.dependencies]
laravel-rust = { version = "0.1.4", default-features = false }
serde = { version = "1.0.219", features = ["derive"] }
tokio = { version = "1.44", default-features = false }
```

Each crate inherits and adds only what is its own:

```toml
[package]
name = "laravel-telegram-channel"
description = "Community notification channel for Laravel for Rust: Telegram."
keywords = ["laravel", "notifications", "telegram"]
categories = ["web-programming"]
readme = "README.md"
include = ["src/**", "README.md", "LICENSE", "CHANGELOG.md"]
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true

[lints]
workspace = true

[dependencies]
laravel-rust = { workspace = true }
tokio = { workspace = true, features = ["time"] }
```

- crates.io accepts at most five keywords and five categories. Categories come from its fixed list.
- Leave `homepage` out when it would repeat `repository`. Cargo 1.100 warns about the duplicate.
- `README.md` and `LICENSE` sit inside the crate directory. `cargo package` ships only files under it. Check the result with `cargo package --list -p <crate>`.
- Crates live side by side under `crates/`. Siblings depend on each other through `[workspace.dependencies]`, never through a relative path in a member.

## Dependency versions

1. **Requirements are ranges, never `=` pins.** A published library that pins `serde = "=1.0.228"` cannot be used next to anything that needs `1.0.229`: Cargo stops with `failed to select a version for serde`. Applications may pin. Libraries must not.
2. **The lower bound is the version you built against**, as in `serde = "1.0.219"`. Writing `"1"` claims support for releases nobody tested.
3. **Exact versions live in `Cargo.lock`**, which is committed. That gives reproducible builds here without constraining users.
4. **New versions wait two weeks.** The cooldown in `.cargo/config.toml` makes the resolver skip anything younger, so `cargo add` and `cargo update` stay inside the rule on their own.
5. **Defaults off, features named.** Declare `default-features = false` in the workspace and enable per crate exactly what that crate uses. Tokio never gets `full`.
6. **A dependency must earn its place.** It is popular and maintained, and neither std nor `laravel-rust` already does the job. `cargo tree -d` shows duplicates worth avoiding.
7. **Private by default.** A crate whose types appear in your signatures is a public dependency, and its major release becomes yours. See `rust-library-api`.
8. Dev-dependencies do not reach users. Choose them for the tests.

Update on purpose: run `cargo update`, run the gates, and commit the lockfile by itself.

## Features

- Features only add. No feature removes or changes behavior, and none is named `no-...`.
- `default` stays empty or minimal. A user who writes `default-features = false` must still get a working crate.
- Optional dependencies use `dep:name` so the dependency name does not become a feature by accident.
- Document every feature in the README. When a crate has features, add `[package.metadata.docs.rs]` with `all-features = true`.
- Test helpers for users go behind `test-util`.
- The gate checks each feature alone with `cargo hack` when it is installed. When a crate cannot build without one of several features, such as a database driver, put the cargo-hack flags that skip the impossible combinations in `.cargo/hack-flags`, for example `--exclude-no-default-features --exclude-features default`, and say why in the README.

## Release

Agents never publish. The maintainer does. To prepare:

1. Update `CHANGELOG.md`. A `0.y.z` crate bumps `y` for a breaking change and `z` otherwise.
2. Pass the gate script.
3. Run `cargo semver-checks` if installed, once a previous release exists.
4. Read `cargo package --list -p <crate>` for stray or missing files.
5. Finish with `cargo publish --dry-run --workspace`.
