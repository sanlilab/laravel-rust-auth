//! Issuing, authenticating with, expiring, and revoking API tokens.

mod common;

use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_api_tokens::{HasApiTokens, PersonalAccessToken};

use common::{Admin, user};

#[laravel::test(app = common::create)]
async fn a_token_authenticates_its_owner(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).await?;

    app.get("/api/me")
        .token(token.plain_text.as_str())
        .await
        .assert_ok()
        .assert_json(json!({ "email": "taylor@laravel.com", "token": "laptop" }));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_route_may_take_a_token_or_the_session(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).await?;

    app.get("/either/me")
        .token(token.plain_text.as_str())
        .await
        .assert_ok()
        .assert_json(json!({ "email": "taylor@laravel.com", "token": "laptop" }));

    app.get("/either/me")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    let login = app
        .post("/login")
        .form([("email", "taylor@laravel.com"), ("password", "password")])
        .await;
    login.assert_redirect_to("/");
    app.get("/either/me")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_json(json!({ "email": "taylor@laravel.com", "token": null }));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn using_a_token_records_when_it_was_last_used(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).await?;

    app.get("/api/me").token(token.plain_text.as_str()).await.assert_ok();

    let stored = PersonalAccessToken::find_or_fail(token.token.id).await?;
    assert!(stored.last_used_at.is_some());

    Ok(())
}

#[laravel::test(app = common::create)]
async fn only_the_hash_of_a_token_is_stored(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).await?;
    let (_, secret) = token.plain_text.as_str().split_once('|').unwrap();

    app.assert_database_missing("personal_access_tokens", json!({ "token": secret }))
        .await;
    app.assert_database_has(
        "personal_access_tokens",
        json!({ "id": token.token.id, "token": sha256_hex(secret) }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn requests_without_a_token_are_unauthenticated(app: Application) {
    app.get("/api/me")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
}

#[laravel::test(app = common::create)]
async fn a_token_with_the_wrong_secret_is_rejected(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).await?;
    let forged = format!("{}|{}", token.token.id, "x".repeat(40));

    app.get("/api/me").token(&forged).await.assert_unauthorized();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_malformed_token_is_rejected(app: Application) {
    app.get("/api/me").token("not-a-token").await.assert_unauthorized();
}

#[laravel::test(app = common::create)]
async fn a_revoked_token_is_rejected(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).await?;

    token.token.revoke().await?;

    app.get("/api/me")
        .token(token.plain_text.as_str())
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_user_revokes_one_of_their_tokens_by_its_key(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let laptop = user.create_token("laptop", ["*"]).await?;
    let phone = user.create_token("phone", ["*"]).await?;

    user.revoke_token(laptop.token.id).await?;

    app.get("/api/me")
        .token(laptop.plain_text.as_str())
        .await
        .assert_unauthorized();
    app.get("/api/me").token(phone.plain_text.as_str()).await.assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_user_cannot_revoke_someone_elses_token(app: Application) -> laravel::Result<()> {
    let taylor = user("taylor@laravel.com").await?;
    let abigail = user("abigail@laravel.com").await?;
    let token = taylor.create_token("laptop", ["*"]).await?;

    let error = abigail.revoke_token(token.token.id).await.unwrap_err();

    assert_eq!(error.status(), 404);
    app.get("/api/me").token(token.plain_text.as_str()).await.assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn revoking_every_token_logs_out_every_client(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let laptop = user.create_token("laptop", ["*"]).await?;
    let phone = user.create_token("phone", ["*"]).await?;

    assert_eq!(user.revoke_tokens().await?, 2);

    app.get("/api/me")
        .token(laptop.plain_text.as_str())
        .await
        .assert_unauthorized();
    app.get("/api/me")
        .token(phone.plain_text.as_str())
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_expired_token_is_rejected(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).expires_in(1.hours()).await?;

    app.travel(61.minutes());

    app.get("/api/me")
        .token(token.plain_text.as_str())
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_token_works_until_it_expires(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).expires_in(1.hours()).await?;

    app.travel(59.minutes());

    app.get("/api/me").token(token.plain_text.as_str()).await.assert_ok();

    Ok(())
}

fn expiring_tokens() -> Application {
    common::configure().with_env("API_TOKENS_EXPIRATION", "30").create()
}

#[laravel::test(app = expiring_tokens)]
async fn tokens_expire_after_the_configured_minutes(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).await?;

    app.travel(31.minutes());

    app.get("/api/me")
        .token(token.plain_text.as_str())
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test(app = expiring_tokens)]
async fn a_token_may_opt_out_of_the_configured_expiry(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).never_expires().await?;

    app.travel(1.years());

    app.get("/api/me").token(token.plain_text.as_str()).await.assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_owner_decides_who_may_use_tokens(app: Application) -> laravel::Result<()> {
    let mut user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).await?;

    laravel::model::update!(user { suspended: true }).await?;

    app.get("/api/me")
        .token(token.plain_text.as_str())
        .await
        .assert_unauthorized();

    Ok(())
}

fn prefixed_tokens() -> Application {
    common::configure().with_env("API_TOKENS_PREFIX", "acme_").create()
}

#[laravel::test(app = prefixed_tokens)]
async fn tokens_carry_the_configured_prefix(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("laptop", ["*"]).await?;

    assert!(token.plain_text.as_str().starts_with("acme_"));
    app.get("/api/me").token(token.plain_text.as_str()).await.assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_user_lists_only_their_own_tokens(_app: Application) -> laravel::Result<()> {
    let taylor = user("taylor@laravel.com").await?;
    let abigail = user("abigail@laravel.com").await?;
    let _laptop = taylor.create_token("laptop", ["*"]).await?;
    let _phone = taylor.create_token("phone", ["*"]).await?;
    let _tablet = abigail.create_token("tablet", ["*"]).await?;

    let names: Vec<String> = taylor.tokens().await?.into_iter().map(|token| token.name).collect();

    assert_eq!(names, ["phone", "laptop"]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_token_authenticates_only_its_own_user_type(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let admin = create!(Admin {
        email: "abigail@laravel.com",
        password: "password"
    })
    .await?;
    assert_eq!(user.id, admin.id);
    let user_token = user.create_token("laptop", ["*"]).await?;
    let admin_token = admin.create_token("laptop", ["*"]).await?;

    app.get("/api/admin/me")
        .token(user_token.plain_text.as_str())
        .await
        .assert_unauthorized();
    app.get("/api/me")
        .token(admin_token.plain_text.as_str())
        .await
        .assert_unauthorized();
    app.get("/api/admin/me")
        .token(admin_token.plain_text.as_str())
        .await
        .assert_ok()
        .assert_see("abigail@laravel.com");

    Ok(())
}

fn sha256_hex(secret: &str) -> String {
    use sha2::{Digest, Sha256};

    hex::encode(Sha256::digest(secret.as_bytes()))
}
