---
name: rust-library-api
description: Design the public API of a published Rust crate so it reads well and can change without breaking users. Use when adding or changing anything `pub` (types, traits, functions, errors, features, re-exports), when wrapping another crate's client, when writing rustdoc, and before a release. Covers SemVer hazards, signatures, newtypes, builders, error types, standard traits, sealed traits and documentation. If you are about to type `pub`, read this first.
---

# Public API of a published crate

Everything `pub` is a promise that holds until the next breaking release. Users meet the docs before the code. Design from the call site inward: write the example a user would paste into their app, then make it compile.

## Expose less

- Start private. Use `pub(crate)` inside the crate and `pub` only for what the usage example needs. The `unreachable_pub` lint keeps this honest.
- `lib.rs` is the table of contents: private `mod` lines, then explicit `pub use` lines. One path per item, no glob re-exports, no prelude module.
- Keep struct fields private. A struct whose fields are all public can never gain a field. Plain data that must have public fields gets `#[non_exhaustive]` and a constructor.
- A package is a library first and provides no endpoints. It registers no routes, its browser package has no default URLs, and no config default names a route of its own: the application chooses every path. The work is plain public functions the application calls from its own handlers and business logic. Ready-made handlers, if any, are optional wrappers of a few lines over those functions, and every security rule lives in the functions, so it holds whichever entry point the application uses.
- Keep wrapped crates out of signatures. A foreign type in your API ties your major version to that crate's. Take and return your own types and convert at the boundary. `std` types and the framework's types (`laravel::...`) are the exceptions, since the framework is what you plug into. When users need the raw client, give one clearly named escape hatch and document that it follows the wrapped crate's versions.

## What breaks users

| Change | Breaking | Guard |
|---|---|---|
| Remove, rename or move a public item | yes | Expose less to begin with |
| Add a variant to a public enum | yes | `#[non_exhaustive]` on enums that can grow, errors above all |
| Add a field to a struct with all-public fields | yes | Private fields, or `#[non_exhaustive]` |
| Add a required method to a public trait | yes | Seal traits users only call. Give new methods a default |
| Add or remove a function parameter | yes | Options go through a builder, not positional arguments |
| Tighten a generic bound, add a type parameter without a default | yes | Start with the bounds you need |
| A public type stops being `Send`, `Sync`, `Clone`, ... | yes | Assert auto traits in a test |
| Remove a Cargo feature, or move code behind one | yes | Features only add |
| A crate whose types you expose releases a new major version | yes | Do not expose its types |
| Raise the MSRV | by policy | Only together with `laravel-rust` |
| Add items, impls, defaulted trait methods, features. Loosen bounds | no | |

The complete list is in [references/semver.md](references/semver.md). The `exhaustive_enums` lint makes you choose for every public enum. Unit structs that users name to register something, such as a service provider or a channel, stay as they are. Run `cargo semver-checks` before a release when it is installed.

## Signatures

- Borrow in, own out. Parameters are `&str`, `&[T]`, `&Path`. Never `&String`, `&Vec<T>` or `&Box<T>`. Return owned values or `impl Iterator`.
- Take `impl Into<String>` only where the value is stored, such as a constructor or a builder setter. Take `impl AsRef<Path>` for paths.
- No `bool` or bare `Option` parameter whose meaning is invisible at the call site. `send(message, true)` says nothing. Use an enum or a builder method.
- Three or more optional settings mean a builder. Chain consuming `self -> Self` methods, mark the type `#[must_use]`, validate once in the final step and return `Result` there.
- Names follow std. Conversions are `as_` (free, borrowed), `to_` (costly) and `into_` (consuming). Getters have no `get_` prefix. Constructors are `new`, `with_...` or `from_...`. Type names do not end in `Manager`, `Helper`, `Util`, `Service`, `Data` or `Info`.
- Prefer a concrete type, then a generic, then `dyn`. Do not introduce a trait that has one implementation. Tests fake the provider at the HTTP boundary, not through a mock trait.
- Inherent methods are `async fn`. Public traits spell out `-> impl Future<Output = T> + Send`.
- Types that hold a client or pool are cheap to `Clone` by keeping an `Arc` inside. `Arc<Mutex<T>>`, `Rc` and `Box` do not appear in signatures.
- `#[must_use]` goes on builders and on any value whose silent drop is a bug.

## Types that carry the rules

- Wrap identifiers, tokens and units in newtypes with a private field. Check the invariant in the constructor (`new`, `TryFrom`, `FromStr`) so every holder of the type can trust it. Parse once at the edge, then stay typed.
- Model alternatives as enums and states as types. `Option<bool>` and string states are bugs waiting.
- Secrets get a newtype with a hand-written `Debug` that prints no content, and no `Display`. Provider URLs that embed a token, such as Telegram bot URLs and Discord webhook URLs, are secrets too. That includes the copies inside error messages from the wrapped HTTP client.

## Errors

- One error type per crate, or per family of operations when their failures differ. Derive it with `thiserror`, mark it `#[non_exhaustive]`, keep it `Send + Sync + 'static`.
- Messages are lowercase, have no trailing period, and do not repeat the source's message. The source travels through `#[source]` or `#[from]`, and reporters print the chain.
- Variants name what the caller can act on: rejected, rate limited, unauthorized, unreachable. Where callers branch, add a method such as `is_retryable()` or `retry_after()` so nobody matches on message text.
- Wrap foreign errors as `Box<dyn Error + Send + Sync>` sources or behind your own opaque type. A foreign error type in a variant is a leaked dependency.
- Convert with `From` and `?`. `map_err(|_| ...)` throws the cause away.
- Public signatures never contain `String` errors, `Box<dyn Error>` or `anyhow`.
- Panic only for bugs, meaning an invariant your own code broke. User input, I/O and provider replies return `Err`. Document any reachable panic under `# Panics`.

## Standard traits

- Every public type implements `Debug`. Derive `Clone`, `PartialEq`, `Eq`, `Hash` and `Default` where they are meaningful and you would never take them back.
- `Copy` is a promise too. Give it only to small plain values.
- `Display` is for values users read. Conversions use `From`, `TryFrom`, `FromStr` and `AsRef`, not ad hoc methods.
- `Deref` belongs to smart pointers. Do not use it to fake inheritance.
- Serde impls sit behind a `serde` feature unless serialization is the crate's purpose.

## Sealed traits

Seal a trait that users call but must not implement. You can then add methods to it without a breaking release. The `unnameable_types` lint fires on the private supertrait, which is intended, so mark it `#[expect(unnameable_types, reason = "sealed: downstream crates must not implement Recipient")]`.

## Documentation

- The crate docs are the README: `#![doc = include_str!("../README.md")]`. README examples then run as doctests and cannot rot.
- The README opens with what the crate does, then the install line, the required configuration, and one complete example.
- Every public item has a one-line summary of about fifteen words, then details. Use the sections `# Errors`, `# Panics` and `# Examples` where they apply.
- Examples use `?`, never `unwrap`. Hide scaffolding behind `#` lines. Mark an example that needs the network `no_run`, never `ignore`.
- Link items with intra-doc links such as ``[`Message`]`` and ``[`SendError::RateLimited`]``.

## Example

```rust
use std::fmt;
use std::time::Duration;

/// A bot token. Its content never reaches logs or debug output.
#[derive(Clone)]
pub struct BotToken(String);

impl BotToken {
    pub fn new(token: impl Into<String>) -> Self {
        Self(token.into())
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for BotToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BotToken(***)")
    }
}

/// A chat the bot can write to. Checked once, trusted everywhere after.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChatId(i64);

impl TryFrom<i64> for ChatId {
    type Error = InvalidChatId;

    fn try_from(raw: i64) -> Result<Self, Self::Error> {
        if raw == 0 { Err(InvalidChatId) } else { Ok(Self(raw)) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a chat id is never zero")]
#[non_exhaustive]
pub struct InvalidChatId;

/// Why a message was not delivered.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SendError {
    #[error("the provider rejected the message: {reason}")]
    Rejected { reason: String },
    #[error("the provider is rate limiting this bot")]
    RateLimited { retry_after: Duration },
    #[error("the provider could not be reached")]
    Unreachable(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl SendError {
    /// Whether sending the same message again can succeed.
    #[must_use]
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::RateLimited { .. } | Self::Unreachable(_))
    }
}

/// A message under construction.
#[derive(Debug, Clone)]
#[must_use = "a message does nothing until it is sent"]
pub struct Message {
    text: String,
    silent: bool,
}

impl Message {
    pub fn text(text: impl Into<String>) -> Self {
        Self { text: text.into(), silent: false }
    }

    pub fn silent(mut self) -> Self {
        self.silent = true;
        self
    }
}

mod sealed {
    // A published crate adds: #[expect(unnameable_types, reason = "sealed: ...")]
    pub trait Sealed {}
}

/// Implemented for the route types this crate understands.
///
/// The trait is sealed, so new methods can be added without a breaking release.
pub trait Recipient: sealed::Sealed {
    fn chat(&self) -> ChatId;
}

impl sealed::Sealed for ChatId {}

impl Recipient for ChatId {
    fn chat(&self) -> ChatId {
        *self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn public_types_are_send_and_sync() {
        assert_send_sync::<BotToken>();
        assert_send_sync::<Message>();
        assert_send_sync::<SendError>();
    }

    #[test]
    fn debug_output_hides_the_token() {
        let token = BotToken::new("123:secret");

        assert_eq!(format!("{token:?}"), "BotToken(***)");
        assert_eq!(token.expose(), "123:secret");
    }
}
```

## Before a release

Walk [references/api-guidelines-checklist.md](references/api-guidelines-checklist.md), the official Rust API Guidelines checklist, and resolve every unchecked line that applies.
