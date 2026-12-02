---
name: rust-library-testing
description: Test a published Rust crate the way its users depend on it. Use when writing or reviewing tests, doctests or test helpers, when a change needs proof, and when deciding what to assert for HTTP calls, time, randomness, secrets or error paths. Covers contract tests through the public API, failure paths, mock servers, paused clocks, doctests, property tests and the feature and MSRV matrix.
---

# Testing a library

A library's tests are the proof behind its promises. Each test fails for one reason a user would care about.

## What to test

- Behavior through the public API. Integration tests in `tests/` see only what users see. Unit tests beside the code cover private logic that is hard to reach from outside, such as parsers and validators.
- Failure paths first. Write one test per error variant and per rejected input. The happy path is the smallest part of the contract.
- The exact outbound request, and the handling of every class of reply: success, 4xx with the provider's error body, 429 with `Retry-After`, 5xx, a malformed body, no answer at all.
- Security behavior as observable facts. An expired token is rejected. A used recovery code is rejected the second time. Another user's token is rejected. The stored value is a hash and not the plaintext. `Debug` output and logs contain no secret.
- Auto traits of public types and futures: `Send` and `Sync`.

## What not to test

- The framework, the wrapped client crate, or std.
- Restated definitions. `assert_eq!(TEXT_LIMIT, 4096)` proves nothing. Assert what the constant causes: a message one character over the limit is rejected.
- Details a refactor may change: private call order, struct layout, exact log text.

## How

- Name tests as sentences about behavior: `rejects_an_expired_token`, `waits_as_long_as_the_provider_asks`.
- Arrange, act, assert, with one act per test. Share setup through small builder functions.
- Match errors by structure with `assert_matches!` and a guard. Compare `to_string()` only when the message is the contract.
- No real network, no real sleeps, no real clock, no dependence on test order, no writes to process-wide state. `std::env::set_var` is `unsafe` in edition 2024 for that reason. Pass configuration in.
- HTTP: start a local mock server (`wiremock`) and point the client's base URL at it. Give every mock `.expect(n)` so a missing or repeated request fails the test.
- Time: `#[tokio::test(start_paused = true)]` with `tokio::time::advance`. For wall-clock logic such as TOTP windows, pass the instant in as a parameter or use the framework's time helpers. Do not read the clock deep inside.
- Randomness: assert properties such as length, alphabet and uniqueness across a batch. Never assert an exact value.
- Parsers and round trips get property tests (`proptest`): `decode(encode(x)) == x`, and parsing arbitrary input never panics.
- Doctests are tests. Every public example compiles and runs. Edition 2024 merges a crate's doctests into one binary, so they are cheap.
- Helpers users need for their own tests, such as fakes and builders, live behind a `test-util` feature. Nothing test-only is reachable in a normal build.
- `unwrap` and `expect` are fine inside tests. The lint configuration allows them there.
- To prove a test catches a defect, break the code on purpose and watch the test fail. Use `cargo mutants -f <file> --re <function>` when it is installed. A hand-written script must build in its own `CARGO_TARGET_DIR`, never the repository's: Cargo decides freshness from file times, so a mutant built into the shared directory stays there after the source is restored, and the next run tests the mutant.

## The matrix

The gate script in `rust-crate-packaging` runs the workspace tests on stable and on the MSRV, builds the docs with warnings denied, and checks each crate on its own. Checking alone matters because a workspace build unifies features, which hides a crate that only compiles thanks to a sibling. When a crate has features, `cargo hack check --each-feature` covers each one.

## Example

```rust
use std::time::Duration;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum MessageError {
    #[error("the message is empty")]
    Empty,
    #[error("the message has {actual} characters and the limit is {limit}")]
    TooLong { actual: usize, limit: usize },
}

pub const TEXT_LIMIT: usize = 4096;

pub fn check_text(text: &str) -> Result<(), MessageError> {
    match text.chars().count() {
        0 => Err(MessageError::Empty),
        actual if actual > TEXT_LIMIT => Err(MessageError::TooLong { actual, limit: TEXT_LIMIT }),
        _ => Ok(()),
    }
}

/// How long to wait before the next attempt. The provider's own hint wins over backoff.
pub fn retry_delay(attempt: u32, retry_after: Option<Duration>) -> Duration {
    let backoff = Duration::from_secs(1) * 2_u32.saturating_pow(attempt.min(16));
    retry_after.unwrap_or(backoff).min(Duration::from_mins(5))
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    #[test]
    fn accepts_text_at_the_limit_and_rejects_one_character_more() {
        assert_eq!(check_text(&"a".repeat(TEXT_LIMIT)), Ok(()));

        assert_matches!(
            check_text(&"a".repeat(TEXT_LIMIT + 1)),
            Err(MessageError::TooLong { actual, limit }) if actual == limit + 1
        );
    }

    #[test]
    fn counts_characters_not_bytes() {
        assert_eq!(check_text(&"ş".repeat(TEXT_LIMIT)), Ok(()));
    }

    #[test]
    fn rejects_empty_text() {
        assert_eq!(check_text(""), Err(MessageError::Empty));
    }

    #[test]
    fn the_providers_hint_wins_and_the_cap_holds() {
        let cases = [
            (0, None, Duration::from_secs(1)),
            (3, None, Duration::from_secs(8)),
            (3, Some(Duration::from_secs(30)), Duration::from_secs(30)),
            (40, None, Duration::from_mins(5)),
            (0, Some(Duration::from_hours(1)), Duration::from_mins(5)),
        ];

        for (attempt, hint, expected) in cases {
            assert_eq!(retry_delay(attempt, hint), expected, "attempt {attempt}, hint {hint:?}");
        }
    }
}
```

A request assertion against a mock server. This block is a sketch and is not compiled, since it needs the crate under test:

```rust,ignore
#[tokio::test]
async fn sends_the_text_to_the_chat() -> Result<(), Box<dyn std::error::Error>> {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/bot123:ABC/sendMessage"))
        .and(body_json(json!({ "chat_id": 42, "text": "Deploy finished" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "ok": true, "result": {} })))
        .expect(1)
        .mount(&server)
        .await;

    let telegram = Telegram::new(BotToken::new("123:ABC")).with_base_url(server.uri());

    telegram.send(ChatId::try_from(42)?, Message::text("Deploy finished")).await?;
    Ok(())
}
```
