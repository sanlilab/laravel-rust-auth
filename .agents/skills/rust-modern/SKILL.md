---
name: rust-modern
description: Current Rust idioms for crates whose minimum Rust version is 1.99 (edition 2024). Use whenever you write, port or review Rust in this repository, and before reaching for async-trait, once_cell, lazy_static, cfg-if, a nested if-let, #[allow], an `as` cast, or a helper crate for something std now provides. Also use it to check whether a language feature or std API is allowed at this MSRV. Most Rust in training data predates these features, so consult this list instead of trusting habit.
---

# Modern Rust at MSRV 1.99

Every crate here supports the same minimum Rust version as `laravel-rust`: **1.99**, edition **2024**. Anything stable in 1.99 is allowed. Nothing stabilized later is, even when the installed toolchain accepts it.

Code that ignores the last two years of Rust reads as dated and pulls in crates std has replaced. Write the right-hand column.

## Language

| Dated | Current | Since |
|---|---|---|
| `#[async_trait]` | `async fn` in the trait. A public trait spells out `fn f(&self) -> impl Future<Output = T> + Send` so `Send` is part of the contract | 1.75 |
| `F: Fn() -> Fut, Fut: Future` for a callback awaited in place | `F: AsyncFn()`, `AsyncFnMut`, `AsyncFnOnce`, and async closures | 1.85 |
| Nested `if let` and `match` pyramids | Let chains: `if let Some(a) = x && let Ok(b) = parse(a) && b > 0` | 1.88 |
| A match arm that opens another `if let` | An `if let` guard on the arm | 1.95 |
| `#[allow(lint)]` | `#[expect(lint, reason = "...")]`, which fails once the lint stops firing | 1.81 |
| `fn as_any(&self)` and `as_super()` helpers | Coerce `&dyn Sub` to `&dyn Super` directly | 1.86 |
| Lifetime tricks on `-> impl Trait` | `+ use<'a, T>` names exactly what the return type captures | 1.82, in traits 1.87 |
| `x as u32` between integer types | `u32::from(x)`, `u32::try_from(x)?`, `x.cast_signed()`, `x.cast_unsigned()` | casts 1.87 |

`AsyncFn` bounds cannot require a `Send` future. For a callback whose future is spawned, keep `F: Fn() -> Fut, Fut: Future + Send + 'static`.

## Standard library

| Dated | Current | Since |
|---|---|---|
| `lazy_static!`, `once_cell::sync::Lazy` | `std::sync::LazyLock` | 1.80 |
| `once_cell::sync::OnceCell` | `std::sync::OnceLock` | 1.70 |
| `cfg_if!` | `cfg_select!` | 1.95 |
| `assert!(matches!(x, P))` | `assert_matches!(x, P if guard)`, imported with `use std::assert_matches;` | 1.96 |
| `opt.map_or(true, f)`, `opt.map_or(false, f)` | `opt.is_none_or(f)`, `opt.is_some_and(f)` | 1.82, 1.70 |
| `opt.map(f).unwrap_or_default()` | `opt.map_or_default(f)`, also on `Result` | 1.98 |
| `if flag { Ok(()) } else { Err(e) }` | `flag.ok_or(e)` | 1.98 |
| `Duration::from_secs(5 * 60)` | `Duration::from_mins(5)`, `Duration::from_hours(2)` | 1.91 |
| `n % k == 0` on unsigned integers | `n.is_multiple_of(k)` | 1.87 |
| `retain` plus a second collection | `vec.extract_if(.., pred)`, also on `HashMap` (1.88) and `BTreeMap` (1.91) | 1.87 |
| `windows(2)` and indexing | `array_windows()` with an array pattern | 1.94 |
| `chunks_exact(N)` | `as_chunks::<N>()` | 1.88 |
| `atomic.fetch_update(..)` | `atomic.update(..)`, `atomic.try_update(..)` | 1.95 |
| `v.push(x); v.last_mut()` | `v.push_mut(x)` returns the new element | 1.95 |
| Slicing a `&str` at a byte index that may fall inside a character | `&s[..s.floor_char_boundary(n)]` | 1.91 |
| A wrapper struct that exists only to implement `Display` | `std::fmt::from_fn` | 1.93 |
| `String::from_utf8_lossy(&bytes).into_owned()` | `String::from_utf8_lossy_owned(bytes)` | 1.99 |
| `Result<Result<T, E>, E>` unwrapped by hand | `.flatten()` | 1.89 |
| `split_at_mut` gymnastics for two elements | `slice.get_disjoint_mut([i, j])` | 1.86 |

## Crates std has replaced

| Crate or macro | Use instead |
|---|---|
| `async-trait` | `async fn` in traits |
| `once_cell`, `lazy_static` | `LazyLock`, `OnceLock` |
| `cfg-if` | `cfg_select!` |
| `matches`, `assert_matches` | `matches!`, `assert_matches!` |
| `futures::future::poll_fn`, `futures::ready!`, `tokio::pin!` | `std::future::poll_fn`, `std::task::ready!`, `std::pin::pin!` |
| `num_cpus` | `std::thread::available_parallelism()` |
| `atty`, `is-terminal` | `std::io::IsTerminal` |

Before adding a dependency, check whether std or `laravel-rust` already covers it.

## Edition 2024 behavior worth knowing

- `gen` is a reserved keyword. Name things `generate`. This is why `rand` renamed `Rng::gen` to `random`.
- `std::env::set_var` and `remove_var` are `unsafe`. Do not mutate the environment at runtime or in tests. Pass configuration in.
- `-> impl Trait` captures every generic and lifetime in scope. Narrow it with `use<..>` when the returned value should outlive an argument.
- Temporaries in an `if let` scrutinee drop before the `else` block, and temporaries in a tail expression drop before locals. A lock guard taken in the condition is already released in `else`.
- The prelude includes `Future` and `IntoFuture`.
- Cargo's resolver 3 prefers dependency versions whose `rust-version` fits ours.

## Not available yet

These were stabilized in 1.100, after the MSRV. Do not use them: `bool::toggle`, `str::trim_prefix` and `trim_suffix` (use `strip_prefix(..).unwrap_or(s)`), `Vec::from_fn` (use `(0..n).map(f).collect()`), `Box::map`, `Arc::map`, `mem::DropGuard`, the `Allocator` API, the never type `!` outside return position, and the `[lints.cargo]` manifest table.

## How the MSRV is enforced

- `rust-version = "1.99"` sits in `[workspace.package]` and every crate inherits it. It changes only when `laravel-rust` changes its own.
- The gate runs `cargo +1.99 test`. A newer API fails there with `error[E0658]: use of unstable library feature`.
- Clippy reads `rust-version` on any toolchain and its `incompatible_msrv` lint flags newer std APIs while you write.

## Examples

Language features:

```rust
use std::fmt::Debug;
use std::time::Duration;

/// A public async trait names its future so that `Send` is part of the contract.
pub trait Transport: Send + Sync {
    fn deliver(&self, body: &[u8]) -> impl Future<Output = Result<(), std::io::Error>> + Send;
}

/// Implementations write a plain `async fn`.
#[derive(Debug)]
pub struct Delayed(pub Duration);

impl Transport for Delayed {
    async fn deliver(&self, _body: &[u8]) -> Result<(), std::io::Error> {
        tokio::time::sleep(self.0).await;
        Ok(())
    }
}

/// `AsyncFnMut` fits here because the callback is awaited in place and never spawned.
pub async fn with_retries<T, E>(attempts: u32, mut call: impl AsyncFnMut() -> Result<T, E>) -> Result<T, E> {
    let mut outcome = call().await;
    for _ in 1..attempts {
        if outcome.is_ok() {
            break;
        }
        outcome = call().await;
    }
    outcome
}

pub fn bearer_token(header: Option<&str>) -> Option<&str> {
    if let Some(value) = header
        && let Some(token) = value.strip_prefix("Bearer ")
        && !token.is_empty()
    {
        Some(token)
    } else {
        None
    }
}

#[derive(Debug)]
pub enum Route {
    Chat(String),
    Username(String),
}

pub fn numeric_chat(route: &Route) -> Option<i64> {
    match route {
        Route::Chat(raw) if let Ok(id) = raw.parse() => Some(id),
        Route::Chat(_) | Route::Username(_) => None,
    }
}

#[derive(Debug, Clone, Copy)]
#[expect(clippy::struct_excessive_bools, reason = "mirrors the provider's flags one to one")]
pub struct SendFlags {
    pub silent: bool,
    pub protect: bool,
    pub pin: bool,
    pub preview: bool,
}

pub trait Channel: Debug {}

pub fn describe(channel: &dyn Channel) -> String {
    let debug: &dyn Debug = channel;
    format!("{debug:?}")
}

/// The iterator borrows `names` but not `prefix`, and `use<..>` says so.
pub fn prefixed<'a, T: AsRef<str>>(names: &'a [T], prefix: &str) -> impl Iterator<Item = String> + use<'a, T> {
    let prefix = prefix.to_owned();
    names.iter().map(move |name| format!("{prefix}{}", name.as_ref()))
}
```

Standard library:

```rust
use std::collections::HashSet;
use std::fmt::Display;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

pub const TOKEN_LIFETIME: Duration = Duration::from_hours(12);

static RESERVED_NAMES: LazyLock<HashSet<&str>> = LazyLock::new(|| HashSet::from(["admin", "root"]));

pub fn is_reserved(name: &str) -> bool {
    RESERVED_NAMES.contains(name)
}

/// Shows the start of a secret without slicing inside a character.
pub fn masked(secret: &str) -> impl Display {
    std::fmt::from_fn(move |f| write!(f, "{}***", &secret[..secret.floor_char_boundary(4)]))
}

pub fn take_expired(tokens: &mut Vec<(String, u64)>, now: u64) -> Vec<(String, u64)> {
    tokens.extract_if(.., |(_, expires_at)| *expires_at <= now).collect()
}

pub fn next_sequence(counter: &AtomicU32) -> u32 {
    counter.update(Ordering::Relaxed, Ordering::Relaxed, |current| current.wrapping_add(1))
}

pub fn is_strictly_increasing(codes: &[u32]) -> bool {
    codes.array_windows().all(|[earlier, later]| earlier < later)
}

pub fn should_log(attempt: u32, limit: Option<u32>) -> bool {
    attempt.is_multiple_of(10) && limit.is_none_or(|limit| attempt < limit)
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    #[test]
    fn expired_tokens_leave_the_list() {
        let mut tokens = vec![("old".to_owned(), 10), ("fresh".to_owned(), 99)];

        let expired = super::take_expired(&mut tokens, 50);

        assert_matches!(expired.as_slice(), [(name, 10)] if name == "old");
        assert_eq!(tokens.len(), 1);
    }
}
```
