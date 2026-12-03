# Testing

- [Introduction](#introduction)
- [Generating codes in tests](#generating-codes-in-tests)
- [Testing the setup](#testing-the-setup)
- [Testing the login challenge](#testing-the-login-challenge)
- [Testing recovery codes](#testing-recovery-codes)
- [Testing throttling](#testing-throttling)
- [Testing `Required`](#testing-required)

<a name="introduction"></a>
## Introduction

Nothing in this crate needs faking. A test turns two-factor authentication on for real, computes the codes the user's app would show from the setup key, and sends them to your routes. The secrets and codes live in the test's database, which the framework rolls back when the test ends, and the rate limit counters live in the test application's own cache.

The examples use the `User` model from [Installation](installation.md#your-user-type), the settings routes from [Enabling and Confirming](enabling.md), the login handler from [The Login Challenge](challenge.md#starting-a-challenge), and `handlers::login` served at `POST /two-factor-challenge`, as [The challenge handler](challenge.md#the-challenge-handler) shows. The paths are the application's. They import `User` from your application. The framework's `testing.md` guide covers the rest of the test setup.

<a name="generating-codes-in-tests"></a>
## Generating codes in tests

Add `totp-rs` as a dev-dependency. It's the crate `laravel-two-factor` checks codes with:

```shell
cargo add --dev totp-rs@6
```

Then generate the code for a time from the user's setup key. The defaults of `totp_rs::Builder` are the ones authenticator apps use: SHA-1, six digits, and 30-second steps:

```rust
/// The code an authenticator app with this setup key shows at the time.
fn code_at(setup_key: &str, unix_seconds: i64) -> String {
    let secret = totp_rs::Secret::try_from_base32(setup_key).unwrap();
    let authenticator = totp_rs::Builder::new().with_secret(secret).build().unwrap();

    authenticator.generate(u64::try_from(unix_seconds).unwrap()).to_string()
}

/// The code the app shows now, by the test's clock.
fn current_code(setup_key: &str) -> String {
    code_at(setup_key, laravel::now().timestamp().as_second())
}
```

Two habits keep these tests reliable:

- Call `app.freeze_time()` first. A test that crosses a 30-second boundary between generating a code and sending it would otherwise fail now and then.
- Every code works once, and confirming uses one. After confirming, call `app.travel(30.seconds())` before the login, so the challenge gets the code of a later step.

<a name="testing-the-setup"></a>
## Testing the setup

Post to your settings routes as the logged-in user, read the setup key from the response, and confirm with the current code:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_two_factor as two_factor;

#[laravel::test]
async fn the_first_code_turns_two_factor_on(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;

    let setup = app
        .post("/user/two-factor")
        .acting_as(&user)
        .json(json!({ "password": "password" }))
        .await;
    setup.assert_ok();
    let setup_key = setup.json()["setup_key"].as_str().unwrap().to_owned();
    assert!(!two_factor::is_enabled(&user).await?);

    app.post("/user/two-factor/confirm")
        .acting_as(&user)
        .form([("code", current_code(&setup_key).as_str())])
        .await
        .assert_redirect();

    assert!(two_factor::is_enabled(&user).await?);

    Ok(())
}
```

A wrong code fails validation on the `code` field, so check it with the framework's validation assertions:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_two_factor as two_factor;

#[laravel::test]
async fn a_wrong_code_leaves_two_factor_off(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let _setup = two_factor::enable(&user).await?;

    app.post("/user/two-factor/confirm")
        .acting_as(&user)
        .header("accept", "application/json")
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"]);

    assert!(!two_factor::is_enabled(&user).await?);

    Ok(())
}
```

<a name="testing-the-login-challenge"></a>
## Testing the login challenge

Turn two-factor authentication on with `enable` and `confirm` directly, log in with the password, and answer the challenge with the cookies the login set:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_two_factor as two_factor;

#[laravel::test]
async fn the_login_asks_for_a_code(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let setup = two_factor::enable(&user).await?;
    let setup_key = setup.setup_key().as_str().to_owned();
    two_factor::confirm(&user, &current_code(&setup_key)).await?;
    app.travel(30.seconds());

    let login = app
        .post("/login")
        .form([("email", "taylor@laravel.com"), ("password", "password")])
        .await;
    login.assert_redirect_to("/two-factor-challenge").assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", current_code(&setup_key).as_str())])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    Ok(())
}
```

`with_cookies_from(&login)` carries the session that holds the pending login. Without it, the challenge answers `401` with `TwoFactorError::NoPendingLogin`.

<a name="testing-recovery-codes"></a>
## Testing recovery codes

The `Setup` that `enable` returns holds the recovery codes, so a test can answer the challenge with one:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_two_factor as two_factor;

#[laravel::test]
async fn a_recovery_code_logs_in_once(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let setup = two_factor::enable(&user).await?;
    two_factor::confirm(&user, &current_code(setup.setup_key().as_str())).await?;
    let recovery_code = setup.recovery_codes()[0].as_str();
    let log_in = || app.post("/login").form([("email", "taylor@laravel.com"), ("password", "password")]);

    let first = log_in().await;
    app.post("/two-factor-challenge")
        .with_cookies_from(&first)
        .form([("recovery_code", recovery_code)])
        .await
        .assert_authenticated_as(&user);
    assert_eq!(two_factor::remaining_recovery_codes(&user).await?, 7);

    let second = log_in().await;
    app.post("/two-factor-challenge")
        .with_cookies_from(&second)
        .header("accept", "application/json")
        .form([("recovery_code", recovery_code)])
        .await
        .assert_invalid(&["recovery_code"])
        .assert_guest();

    Ok(())
}
```

<a name="testing-throttling"></a>
## Testing throttling

Send `TWO_FACTOR_ATTEMPTS_PER_MINUTE` wrong answers, then check that the next one is throttled, even with the right code:

```rust
use laravel::model::create;
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::prelude::*;
use laravel_two_factor as two_factor;

#[laravel::test]
async fn wrong_codes_are_throttled(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let setup = two_factor::enable(&user).await?;
    let setup_key = setup.setup_key().as_str().to_owned();
    two_factor::confirm(&user, &current_code(&setup_key)).await?;
    app.travel(30.seconds());
    let login = app
        .post("/login")
        .form([("email", "taylor@laravel.com"), ("password", "password")])
        .await;
    let answer = |code: &str| {
        app.post("/two-factor-challenge")
            .with_cookies_from(&login)
            .header("accept", "application/json")
            .form([("code", code)])
    };

    for _ in 0..5 {
        answer("000000").await.assert_unprocessable();
    }

    answer(&current_code(&setup_key))
        .await
        .assert_too_many_requests()
        .assert_error::<TooManyAttempts>();

    Ok(())
}
```

The time is frozen, so the bucket doesn't refill during the test. The application's `src/testing.rs` sets `CACHE_STORE=memory`, and each test runs its own application, so the counters of one test never reach another.

<a name="testing-required"></a>
## Testing `Required`

`acting_as` logs a user in without a challenge, so it works for routes behind `Required`. Only the user's credential decides:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_two_factor::TwoFactorError;

#[laravel::test]
async fn the_admin_area_needs_two_factor(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;

    app.get("/admin")
        .acting_as(&user)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_error::<TwoFactorError>();
    app.get("/admin").acting_as(&user).await.assert_redirect_to("/settings/security");

    Ok(())
}
```
