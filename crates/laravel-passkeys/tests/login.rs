//! Logging in with a passkey, and how it meets two-factor authentication.

mod common;

use std::net::Ipv6Addr;

use laravel::rate_limit::TooManyAttempts;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel_passkeys::PasskeyError;

use common::{Browser, user};

#[laravel::test(app = common::create)]
async fn a_passkey_logs_its_owner_in(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();

    let response = browser.log_in(&app).await?;

    response.assert_ok().assert_authenticated_as(&user);
    assert_eq!(response.json(), json!({ "two_factor": false }));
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

#[laravel::test(app = common::with_database_cache)]
async fn asking_for_login_options_again_replaces_the_sessions_ceremony(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();
    let first = app
        .post("/passkeys/login/options")
        .header("accept", "application/json")
        .await;
    first.assert_ok();
    let entries = common::cache_entries().await?;

    let again = app
        .post("/passkeys/login/options")
        .with_cookies_from(&first)
        .header("accept", "application/json")
        .await;

    again.assert_ok();
    assert_eq!(
        common::cache_entries().await?,
        entries,
        "the earlier ceremony left the cache"
    );
    let credential = browser.get(&again.json())?;
    app.post("/passkeys/login")
        .with_cookies_from(&again)
        .json(json!({ "credential": credential }))
        .await
        .assert_ok();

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

#[laravel::test(app = common::with_database_cache)]
async fn a_client_asking_for_login_options_too_often_is_throttled_before_anything_is_stored(
    app: Application,
) -> laravel::Result<()> {
    for _ in 0..30 {
        app.post("/passkeys/login/options").await.assert_ok();
    }
    let entries = common::cache_entries().await?;

    app.post("/passkeys/login/options")
        .await
        .assert_too_many_requests()
        .assert_error::<TooManyAttempts>();

    assert_eq!(
        common::cache_entries().await?,
        entries,
        "a refused request stores no ceremony"
    );
    app.post("/passkeys/login/options")
        .with_ip([203, 0, 113, 7])
        .await
        .assert_ok();

    Ok(())
}

fn two_login_options_a_minute() -> Application {
    common::configure()
        .with_env("PASSKEYS_LOGIN_OPTIONS_PER_MINUTE", "2")
        .create()
}

#[laravel::test(app = two_login_options_a_minute)]
async fn addresses_in_one_ipv6_network_share_a_limit(app: Application) {
    let ask_from = |network: u16, host: u16| {
        app.post("/passkeys/login/options")
            .with_ip(Ipv6Addr::new(0x2001, 0xdb8, 0, network, 0, 0, 0, host))
    };

    ask_from(1, 1).await.assert_ok();
    ask_from(1, 2).await.assert_ok();
    ask_from(1, 3)
        .await
        .assert_too_many_requests()
        .assert_error::<TooManyAttempts>();
    ask_from(2, 1).await.assert_ok();
}

/// Answers without the session that asked for options, so every attempt fails after it's counted.
#[laravel::test(app = common::create)]
async fn passkey_logins_are_throttled(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();
    let (_, credential) = browser.sign_in(&app).await?;
    let answer = || app.post("/passkeys/login").json(json!({ "credential": credential }));

    for _ in 0..10 {
        answer()
            .await
            .assert_unprocessable()
            .assert_error_where(|error: &PasskeyError| matches!(error, PasskeyError::NoCeremony));
    }

    answer()
        .await
        .assert_too_many_requests()
        .assert_error::<TooManyAttempts>();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_login_without_a_credential_fails_validation(app: Application) {
    app.post("/passkeys/login")
        .header("accept", "application/json")
        .json(json!({ "remember": true }))
        .await
        .assert_invalid(&["credential"]);
}

fn two_attempts_a_minute() -> Application {
    common::configure()
        .with_env("PASSKEYS_ATTEMPTS_PER_MINUTE", "2")
        .create()
}

/// Answers a ceremony the session did start, with a signature that doesn't verify.
async fn log_in_with_a_bad_signature(browser: &mut Browser, app: &Application) -> laravel::Result<TestResponse> {
    let (options, mut credential) = browser.sign_in(app).await?;
    credential["response"]["signature"] = json!("AAAA");

    Ok(app
        .post("/passkeys/login")
        .with_cookies_from(&options)
        .json(json!({ "credential": credential }))
        .await)
}

#[laravel::test(app = two_attempts_a_minute)]
async fn a_successful_passkey_login_starts_the_count_over(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();
    log_in_with_a_bad_signature(&mut browser, &app)
        .await?
        .assert_unprocessable();

    browser.log_in(&app).await?.assert_ok();

    for _ in 0..2 {
        log_in_with_a_bad_signature(&mut browser, &app)
            .await?
            .assert_unprocessable()
            .assert_error_where(|error: &PasskeyError| matches!(error, PasskeyError::Rejected(_)));
    }
    log_in_with_a_bad_signature(&mut browser, &app)
        .await?
        .assert_too_many_requests();

    Ok(())
}
