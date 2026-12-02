# Testing

- [Introduction](#introduction)
- [Sending a token](#sending-a-token)
- [Acting as a user skips the guard](#acting-as-a-user-skips-the-guard)
- [Testing abilities](#testing-abilities)
- [Testing expiry and revocation](#testing-expiry-and-revocation)
- [Testing pruning](#testing-pruning)

<a name="introduction"></a>
## Introduction

Test your token routes the way a client calls them: create a real token in the test, and send it in the `Authorization` header. The tokens live in the test's database, which the framework rolls back when the test ends, so nothing needs faking.

The examples use the `User` model from [Installation](installation.md#your-user-type) and the routes from [Authenticating Requests](authentication.md#protecting-routes), [Token Abilities](abilities.md#checking-abilities-with-middleware), and [Issuing and Revoking Tokens](tokens.md#revoking-tokens). They import `User` from your application. The framework's `testing.md` guide covers the rest of the test setup.

<a name="sending-a-token"></a>
## Sending a token

`create_token` works in a test as it does in your application. Pass the plain text to the request's `token` method, which sets the `Authorization: Bearer` header:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_api_tokens::HasApiTokens;

#[laravel::test]
async fn a_token_authenticates_its_owner(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let token = user.create_token("laptop", ["*"]).await?;

    app.get("/api/me")
        .token(token.plain_text.as_str())
        .await
        .assert_ok()
        .assert_see("taylor@laravel.com");

    Ok(())
}
```

A request without a token, or with a wrong one, gets a `401` when it expects JSON:

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_wrong_token_is_rejected(app: Application) {
    app.get("/api/me")
        .token("1|not-the-secret")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
}
```

<a name="acting-as-a-user-skips-the-guard"></a>
## Acting as a user skips the guard

`acting_as(&user)` logs the user in without running `ApiTokens`, so the request has no token. Routes that only need the user pass, but every route behind `Abilities` answers `401`, because [abilities belong to tokens](abilities.md#requests-the-session-authenticated):

```rust
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn acting_as_has_no_token_abilities(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;

    app.get("/api/me").acting_as(&user).await.assert_ok();
    app.get("/api/servers")
        .acting_as(&user)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    Ok(())
}
```

Create a token with the abilities you want, and send it with `token`, to test those routes.

<a name="testing-abilities"></a>
## Testing abilities

Create one token with the ability and one without, and check that the route lets only the first through. `assert_error_where` checks which ability the `403` names:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_api_tokens::{ApiTokenError, HasApiTokens};

#[laravel::test]
async fn listing_servers_needs_the_read_ability(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let reader = user.create_token("reader", ["servers:read"]).await?;
    let deployer = user.create_token("deployer", ["servers:deploy"]).await?;

    app.get("/api/servers").token(reader.plain_text.as_str()).await.assert_ok();
    app.get("/api/servers")
        .token(deployer.plain_text.as_str())
        .await
        .assert_forbidden()
        .assert_error_where(|error: &ApiTokenError| {
            matches!(error, ApiTokenError::MissingAbility(ability) if ability == "servers:read")
        });

    Ok(())
}
```

<a name="testing-expiry-and-revocation"></a>
## Testing expiry and revocation

`app.travel` moves the clock the guard reads, so a test can step past a token's expiry:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_api_tokens::HasApiTokens;

#[laravel::test]
async fn a_token_stops_working_when_it_expires(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let token = user.create_token("laptop", ["*"]).expires_in(1.hours()).await?;

    app.travel(59.minutes());
    app.get("/api/me").token(token.plain_text.as_str()).await.assert_ok();

    app.travel(2.minutes());
    app.get("/api/me").token(token.plain_text.as_str()).await.assert_unauthorized();

    Ok(())
}
```

To test `API_TOKENS_EXPIRATION`, build the application with the variable set, and name that function in the test's attribute, as the framework's testing guide shows with `with_env`.

Revoke through your own route, then check that the token no longer works:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_api_tokens::HasApiTokens;

#[laravel::test]
async fn a_revoked_token_stops_working(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let token = user.create_token("laptop", ["*"]).await?;

    app.delete(format!("/settings/tokens/{}", token.token.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.get("/api/me").token(token.plain_text.as_str()).await.assert_unauthorized();
    app.assert_database_missing("personal_access_tokens", json!({ "id": token.token.id }))
        .await;

    Ok(())
}
```

<a name="testing-pruning"></a>
## Testing pruning

Run the command with `app.command`, after traveling past the expiry:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_api_tokens::HasApiTokens;

#[laravel::test]
async fn pruning_deletes_tokens_that_expired_long_ago(app: Application) -> laravel::Result<()> {
    let user = create!(User { email: "taylor@laravel.com", password: "password" }).await?;
    let expired = user.create_token("old laptop", ["*"]).expires_in(1.hours()).await?;
    let lasting = user.create_token("ci", ["*"]).never_expires().await?;

    app.travel(26.hours());
    app.command("api-tokens:prune-expired --hours=24").await.assert_successful();

    app.assert_database_missing("personal_access_tokens", json!({ "id": expired.token.id }))
        .await;
    app.assert_database_has("personal_access_tokens", json!({ "id": lasting.token.id }))
        .await;

    Ok(())
}
```
