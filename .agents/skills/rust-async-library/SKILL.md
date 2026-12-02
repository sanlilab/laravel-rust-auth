---
name: rust-async-library
description: Write async Rust for a library that runs inside someone else's Tokio application. Use when writing or reviewing any `async fn`, `.await`, spawn, lock, channel, timeout, retry or outbound HTTP call, when defining an async trait, and when testing time-dependent code. Covers Send futures, cancellation safety, blocking work, lock choice, deadlines, retries and paused-clock tests.
---

# Async code in a library

The application owns the runtime and the library is a guest in it. A guest never blocks a worker thread, never keeps working after its caller left without saying so, and never assumes its futures run to completion.

## Rules

1. **Do not create runtimes or call `block_on`.** Expose `async fn` and let the caller drive it.
2. **Every future you return is `Send`.** Tokio moves tasks between threads, and a future that is not `Send` cannot be spawned. Do not hold an `Rc`, a `RefCell` borrow or a `std::sync::MutexGuard` across an `.await`. The `future_not_send` and `await_holding_lock` lints catch most cases. Assert it in a test for the public entry points.
3. **Any `.await` may be the last line that runs.** The caller can drop your future at every await point: the client disconnects, a timeout fires, a `select!` picks another branch. Leave nothing half done across an await. Change state after the await that can fail, group database writes in a transaction, and hand work that must finish to the framework's queue.
4. **Never block the thread.** No `std::thread::sleep`, no blocking file or network I/O on request paths, no CPU work longer than a few hundred microseconds between awaits. Password hashing, key derivation, image work and large parsing go through `tokio::task::spawn_blocking`.
5. **Every outbound call has a deadline.** A provider that never answers must not pin a queue worker forever. Set the client's timeout or wrap the call in `tokio::time::timeout`, and turn the elapsed case into a typed error.
6. **Retry only what is safe to repeat.** Retry idempotent calls on transport errors, 5xx and 429. Honor `Retry-After`. Back off exponentially with a cap and jitter. Never retry a 4xx that says the request itself is wrong. The framework's queue retries jobs as well, so classify errors with `is_retryable()` and let a permanent failure fail once.
7. **Spawn rarely and keep the handle.** Await work inline when the caller waits for it. Fan out with `JoinSet`: dropping it aborts its tasks, so cancellation reaches the children. A bare `tokio::spawn` whose handle is dropped is a leak with no error path.
8. **Pick the lock by what it guards.** `std::sync::Mutex` for short critical sections with no `.await` inside. `tokio::sync::Mutex` only when the guard must live across an await, such as one task refreshing a token while the others wait. No shared mutable state is better still: clone a handle, send a message, or use an atomic.
9. **No work in `Drop`.** Destructors cannot await and must not block. Offer an explicit `async fn close(self)` when cleanup needs I/O.
10. **`async` only when something awaits.** A function without an await point is a plain function.

## Async traits

Private traits use `async fn`. A public trait declares `fn name(&self) -> impl Future<Output = T> + Send`, and implementations write `async fn`. A plain `async fn` in a public trait leaves `Send` unspecified, and callers then cannot spawn it.

Such traits are not dyn compatible. Prefer generics. When `dyn` is required, add an object-safe method returning `Pin<Box<dyn Future<Output = T> + Send + '_>>`. Do not add `async-trait`.

`AsyncFn` bounds cannot require a `Send` future. Use them for callbacks awaited in place. For a callback whose future is spawned, keep `F: Fn() -> Fut, Fut: Future + Send + 'static`.

## Time in tests

Enable Tokio's `test-util` feature for dev builds and start each timing test with `#[tokio::test(start_paused = true)]`. Sleeps and timeouts then resolve instantly and in a fixed order. No test waits for real time.

## Example

```rust
use std::error::Error;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout};

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CallError {
    #[error("the provider did not answer in time")]
    TimedOut,
    #[error("the provider rejected the credentials")]
    Unauthorized,
    #[error("a worker task failed")]
    Worker(#[source] Box<dyn Error + Send + Sync>),
}

impl CallError {
    #[must_use]
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::TimedOut)
    }
}

/// Puts a deadline on a provider call.
pub async fn with_deadline<T>(
    limit: Duration,
    call: impl Future<Output = Result<T, CallError>>,
) -> Result<T, CallError> {
    timeout(limit, call).await.unwrap_or(Err(CallError::TimedOut))
}

/// Where access tokens come from. The future is `Send`, so callers can spawn it.
pub trait TokenSource: Send + Sync {
    fn fetch(&self) -> impl Future<Output = Result<(String, Duration), CallError>> + Send;
}

/// Caches one access token. Concurrent callers wait for a single refresh.
pub struct TokenCache<S> {
    source: S,
    current: Mutex<Option<(String, Instant)>>,
}

impl<S> fmt::Debug for TokenCache<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenCache").finish_non_exhaustive()
    }
}

impl<S: TokenSource> TokenCache<S> {
    pub fn new(source: S) -> Self {
        Self { source, current: Mutex::new(None) }
    }

    /// Returns the cached token, fetching a new one when it has expired.
    ///
    /// Cancel safe: a dropped call leaves the cache as it was.
    pub async fn token(&self) -> Result<String, CallError> {
        // Held across the await on purpose. The guard is what makes the refresh single flight.
        let mut current = self.current.lock().await;
        if let Some((token, expires_at)) = current.as_ref()
            && Instant::now() < *expires_at
        {
            return Ok(token.clone());
        }
        let (token, lifetime) = self.source.fetch().await?;
        *current = Some((token.clone(), Instant::now() + lifetime));
        Ok(token)
    }
}

/// Moves CPU-heavy work off the async threads.
pub async fn hash_code(code: String) -> Result<String, CallError> {
    tokio::task::spawn_blocking(move || slow_hash(&code))
        .await
        .map_err(|join| CallError::Worker(join.into()))
}

fn slow_hash(code: &str) -> String {
    code.chars().rev().collect()
}

/// Reaches every recipient at once. Dropping the returned future aborts the calls still running.
pub async fn deliver_all<S>(cache: Arc<TokenCache<S>>, recipients: Vec<u64>) -> Vec<Result<u64, CallError>>
where
    S: TokenSource + 'static,
{
    let mut calls = JoinSet::new();
    for recipient in recipients {
        let cache = Arc::clone(&cache);
        calls.spawn(async move {
            let _token = with_deadline(Duration::from_secs(10), cache.token()).await?;
            Ok(recipient)
        });
    }

    let mut outcomes = Vec::with_capacity(calls.len());
    while let Some(joined) = calls.join_next().await {
        outcomes.push(joined.unwrap_or_else(|join| Err(CallError::Worker(join.into()))));
    }
    outcomes
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    struct Counting(AtomicU32);

    impl TokenSource for Counting {
        async fn fetch(&self) -> Result<(String, Duration), CallError> {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let call = self.0.fetch_add(1, Ordering::Relaxed);
            Ok((format!("token-{call}"), Duration::from_mins(30)))
        }
    }

    fn assert_send<T: Send>(value: T) -> T {
        value
    }

    #[tokio::test(start_paused = true)]
    async fn fetches_again_only_after_the_token_expires() {
        let cache = TokenCache::new(Counting(AtomicU32::new(0)));

        assert_matches!(assert_send(cache.token()).await.as_deref(), Ok("token-0"));
        assert_matches!(cache.token().await.as_deref(), Ok("token-0"));

        tokio::time::advance(Duration::from_mins(31)).await;

        assert_matches!(cache.token().await.as_deref(), Ok("token-1"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_silent_provider_becomes_a_timeout() {
        let silent = std::future::pending::<Result<(), CallError>>();

        let outcome = with_deadline(Duration::from_secs(10), silent).await;

        assert_matches!(outcome, Err(CallError::TimedOut));
    }
}
```
