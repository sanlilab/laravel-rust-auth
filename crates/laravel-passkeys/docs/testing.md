# Testing

- [Introduction](#introduction)
- [Testing without an authenticator](#testing-without-an-authenticator)
- [A software authenticator](#a-software-authenticator)
- [Testing registration and login](#testing-registration-and-login)
- [Testing throttling](#testing-throttling)

<a name="introduction"></a>
## Introduction

Many passkey tests need no authenticator: listing and deleting passkeys, the shape of the options, and who may call which route. A test that registers a passkey or logs in with one needs something that signs like an authenticator. The `webauthn-authenticator-rs` crate, from the authors of `webauthn-rs`, has a software authenticator for that, and the crate's own tests use it.

The examples use the `User` model from [Installation](installation.md#your-user-type), and the crate's handlers served at the paths [Your routes](installation.md#your-routes) chose. Use your application's own paths. They import `User` from your application. The framework's `testing.md` guide covers the rest of the test setup.

<a name="testing-without-an-authenticator"></a>
## Testing without an authenticator

`acting_as` logs a user in for the management routes, and guests get a `401`:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn registration_asks_for_a_discoverable_passkey(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;

    app.post("/user/passkeys/options")
        .acting_as(&user)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({
            "publicKey": {
                "authenticatorSelection": { "residentKey": "required", "userVerification": "required" },
            },
        }));
    app.get("/user/passkeys").acting_as(&user).await.assert_ok().assert_json(json!([]));

    Ok(())
}

#[laravel::test]
async fn guests_cannot_register_passkeys(app: Application) {
    app.post("/user/passkeys/options")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
}
```

`assert_json` checks only the fields you give it, so the test doesn't depend on the challenge or the user handle.

<a name="a-software-authenticator"></a>
## A software authenticator

Add the software authenticator and `serde_json` as dev-dependencies:

```shell
cargo add --dev webauthn-authenticator-rs@0.6.2 --no-default-features --features softpasskey
cargo add --dev serde_json
```

The authenticator signs for one origin, which must be the relying party's. Set `APP_URL` to `http://localhost` in the `with_envs` list of your application's `src/testing.rs`, or in `.env.testing`, and use the same origin in the helper below.

The helper plays the browser: it answers the server's options as `navigator.credentials.create` and `navigator.credentials.get` would. The software authenticator can't keep discoverable credentials, so the helper asks it for a plain one, and keeps the credential ID and the user handle itself, as a discoverable passkey would:

```rust
use laravel::auth::Authenticatable;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;
use webauthn_authenticator_rs::WebauthnAuthenticator;
use webauthn_authenticator_rs::prelude::{CreationChallengeResponse, RequestChallengeResponse, Url};
use webauthn_authenticator_rs::softpasskey::SoftPasskey;

/// A browser with a software authenticator that holds one passkey.
pub struct Browser {
    authenticator: SoftPasskey,
    origin: Url,
    user_handle: Option<String>,
    credential_id: Option<String>,
}

impl Browser {
    pub fn new() -> Self {
        Self {
            authenticator: SoftPasskey::new(true),
            origin: Url::parse("http://localhost").unwrap(),
            user_handle: None,
            credential_id: None,
        }
    }

    /// Registers a passkey for the user, returning the answer of your route that stores it.
    pub async fn register<U: Authenticatable>(&mut self, app: &Application, user: &U, name: &str) -> TestResponse {
        let options = app
            .post("/user/passkeys/options")
            .acting_as(user)
            .header("accept", "application/json")
            .await;
        options.assert_ok();
        let credential = self.create(&options.json());

        app.post("/user/passkeys")
            .acting_as(user)
            .with_cookies_from(&options)
            .json(json!({ "name": name, "credential": credential }))
            .await
    }

    /// Logs in with the passkey, returning the answer of your login route.
    pub async fn log_in(&mut self, app: &Application) -> TestResponse {
        let options = app
            .post("/login/passkey/options")
            .header("accept", "application/json")
            .await;
        options.assert_ok();
        let credential = self.get(&options.json());

        app.post("/login/passkey")
            .with_cookies_from(&options)
            .json(json!({ "credential": credential }))
            .await
    }

    pub fn create(&mut self, options: &Value) -> Value {
        self.user_handle = options["publicKey"]["user"]["id"].as_str().map(str::to_owned);
        let mut plain = options.clone();
        plain["publicKey"]["authenticatorSelection"]["requireResidentKey"] = json!(false);
        let options: CreationChallengeResponse = serde_json::from_value(plain).unwrap();
        let credential = self.authenticator.do_registration(self.origin.clone(), options).unwrap();
        let credential = serde_json::to_value(credential).unwrap();
        self.credential_id = credential["rawId"].as_str().map(str::to_owned);

        credential
    }

    pub fn get(&mut self, options: &Value) -> Value {
        let mut options = options.clone();
        options["publicKey"]["allowCredentials"] = json!([{ "type": "public-key", "id": self.credential_id }]);
        let options: RequestChallengeResponse = serde_json::from_value(options).unwrap();
        let credential = self.authenticator.do_authentication(self.origin.clone(), options).unwrap();
        let mut credential = serde_json::to_value(credential).unwrap();
        credential["response"]["userHandle"] = json!(self.user_handle);

        credential
    }
}
```

`register` and `log_in` send the cookies of the options response with the answer, as a browser does, so the answer reaches the session that holds the ceremony.

<a name="testing-registration-and-login"></a>
## Testing registration and login

With the helper, a test registers a passkey as the logged-in user, then logs in with it as a guest:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_registered_passkey_logs_its_owner_in(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let mut browser = Browser::new();

    browser
        .register(&app, &user, "MacBook")
        .await
        .assert_created()
        .assert_json(json!({ "name": "MacBook" }));

    browser
        .log_in(&app)
        .await
        .assert_ok()
        .assert_json(json!({ "two_factor": false }))
        .assert_authenticated_as(&user);

    Ok(())
}
```

A deleted passkey stops logging in, even though the authenticator still holds it:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_passkeys::PasskeyError;

#[laravel::test]
async fn a_deleted_passkey_cannot_log_in(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await.assert_created();
    let passkey = &laravel_passkeys::passkeys(&user).await?[0];

    app.delete(format!("/user/passkeys/{}", passkey.id))
        .acting_as(&user)
        .await
        .assert_no_content();

    browser
        .log_in(&app)
        .await
        .assert_unprocessable()
        .assert_error::<PasskeyError>()
        .assert_guest();

    Ok(())
}
```

With a login handler that [asks for a two-factor code](two-factor.md), the same helper tests a login that waits for one: assert `json!({ "two_factor": true })` and `assert_guest()`, then answer the challenge with the login's cookies, as `laravel-two-factor`'s testing guide shows.

<a name="testing-throttling"></a>
## Testing throttling

The login's rate limit counts every answer before it checks anything, and only a successful login starts it over. An answer sent without the session that asked for options fails with `PasskeyError::NoCeremony` after it's counted, so a test can spend the limit with one signed credential:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn passkey_logins_are_throttled(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await.assert_created();
    let options = app.post("/login/passkey/options").header("accept", "application/json").await;
    let credential = browser.get(&options.json());
    let answer = || app.post("/login/passkey").json(json!({ "credential": credential }));

    for _ in 0..10 {
        answer().await.assert_unprocessable();
    }

    answer().await.assert_too_many_requests();

    Ok(())
}
```

Requests for login options count against a limit of their own, `PASSKEYS_LOGIN_OPTIONS_PER_MINUTE`, `30` by default, and every login asks for options first. Each test runs its own application, and the application's `src/testing.rs` sets `CACHE_STORE=memory`, so one test's attempts never reach another.
