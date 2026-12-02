//! Logging in with a passkey, and how it meets two-factor authentication.

mod common;

use laravel::testing::prelude::*;
use laravel_passkeys::PasskeyError;
use laravel_two_factor as two_factor;

use common::{Browser, user};

#[laravel::test(app = common::create)]
async fn a_passkey_logs_its_owner_in(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();

    let response = browser.log_in(&app).await?;

    response
        .assert_ok()
        .assert_json(json!({ "redirect": "/", "two_factor": false }))
        .assert_authenticated_as(&user);
    app.get("/whoami")
        .with_cookies_from(&response)
        .await
        .assert_see("taylor@laravel.com");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn logging_in_records_when_the_passkey_was_used(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();

    browser.log_in(&app).await?.assert_ok();

    let passkeys = laravel_passkeys::passkeys(&user).await?;
    assert!(passkeys[0].last_used_at.is_some());

    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_unknown_passkey_is_rejected(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();
    app.assert_database_count("passkeys", 1).await;
    laravel::db::table("passkeys").delete().await?;

    browser
        .log_in(&app)
        .await?
        .assert_unprocessable()
        .assert_error::<PasskeyError>()
        .assert_guest();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_passkey_answered_with_another_user_handle_is_rejected(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();
    let (options, mut credential) = browser.sign_in(&app).await?;
    credential["response"]["userHandle"] = json!("AAAAAAAAAAAAAAAAAAAAAA");

    app.post("/passkeys/login")
        .with_cookies_from(&options)
        .json(json!({ "credential": credential }))
        .await
        .assert_unprocessable()
        .assert_error_where(|error: &PasskeyError| matches!(error, PasskeyError::Rejected(_)))
        .assert_guest();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_signature_for_another_challenge_is_rejected(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();
    let (_, stale) = browser.sign_in(&app).await?;
    let (options, _) = browser.sign_in(&app).await?;

    app.post("/passkeys/login")
        .with_cookies_from(&options)
        .json(json!({ "credential": stale }))
        .await
        .assert_unprocessable()
        .assert_guest();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_login_challenge_works_once(app: Application) -> laravel::Result<()> {
    login_challenge_works_once(&app).await
}

#[laravel::test(app = common::with_cookie_sessions)]
async fn a_login_challenge_works_once_even_when_the_cookie_is_sent_again(app: Application) -> laravel::Result<()> {
    login_challenge_works_once(&app).await
}

async fn login_challenge_works_once(app: &Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(app, &user, "MacBook").await?.assert_created();
    let (options, credential) = browser.sign_in(app).await?;

    let first = app
        .post("/passkeys/login")
        .with_cookies_from(&options)
        .json(json!({ "credential": credential }))
        .await;
    first.assert_ok();

    app.post("/passkeys/login")
        .with_cookies_from(&options)
        .json(json!({ "credential": credential }))
        .await
        .assert_unprocessable()
        .assert_error_where(|error: &PasskeyError| matches!(error, PasskeyError::NoCeremony));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_signature_counter_lower_than_one_already_seen_is_rejected(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();
    let (earlier_options, earlier) = browser.sign_in(&app).await?;
    let (later_options, later) = browser.sign_in(&app).await?;

    app.post("/passkeys/login")
        .with_cookies_from(&later_options)
        .json(json!({ "credential": later }))
        .await
        .assert_ok();

    app.post("/passkeys/login")
        .with_cookies_from(&earlier_options)
        .json(json!({ "credential": earlier }))
        .await
        .assert_unprocessable()
        .assert_error_where(|error: &PasskeyError| matches!(error, PasskeyError::Rejected(_)))
        .assert_guest();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_passkey_of_a_user_who_may_not_log_in_is_rejected(app: Application) -> laravel::Result<()> {
    let mut user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();
    laravel::model::update!(user { suspended: true }).await?;

    browser.log_in(&app).await?.assert_unprocessable().assert_guest();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn passkey_logins_are_throttled(app: Application) -> laravel::Result<()> {
    for _ in 0..10 {
        app.post("/passkeys/login").json(json!({})).await.assert_unprocessable();
    }

    app.post("/passkeys/login")
        .json(json!({}))
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_passkey_skips_the_two_factor_challenge_by_default(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = user("taylor@laravel.com").await?;
    enable_two_factor(&user).await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();

    browser
        .log_in(&app)
        .await?
        .assert_json(json!({ "two_factor": false }))
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test(app = common::with_two_factor)]
async fn passkeys_may_still_require_the_two_factor_code(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = user("taylor@laravel.com").await?;
    let secret = enable_two_factor(&user).await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();
    app.travel(30.seconds());

    let login = browser.log_in(&app).await?;
    login
        .assert_json(json!({ "redirect": "/two-factor-challenge", "two_factor": true }))
        .assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", code(&secret)?.as_str())])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test(app = common::with_two_factor)]
async fn users_without_two_factor_log_straight_in_with_a_passkey(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();

    browser
        .log_in(&app)
        .await?
        .assert_json(json!({ "two_factor": false }))
        .assert_authenticated_as(&user);

    Ok(())
}

async fn enable_two_factor(user: &common::User) -> laravel::Result<String> {
    let setup = two_factor::enable(user).await?;
    let secret = setup.setup_key().as_str().to_owned();
    two_factor::confirm(user, &code(&secret)?).await?;

    Ok(secret)
}

fn code(secret: &str) -> laravel::Result<String> {
    let secret = totp_rs::Secret::try_from_base32(secret).map_err(|error| laravel::Error::msg(error.to_string()))?;
    let authenticator = totp_rs::Builder::new()
        .with_secret(secret)
        .with_account_name("test")
        .build()
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(authenticator
        .generate(u64::try_from(laravel::now().timestamp().as_second())?)
        .to_string())
}
