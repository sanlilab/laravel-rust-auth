//! The second step of a login: codes, recovery codes, replays, and throttling.

mod common;

use laravel::rate_limit::TooManyAttempts;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel_two_factor::{self as two_factor, TwoFactorError};

use common::{code_at, current_code, user, user_with_two_factor};

async fn log_in(app: &Application, email: &str) -> TestResponse {
    app.post("/login")
        .form([("email", email), ("password", "password")])
        .await
}

#[laravel::test(app = common::create)]
async fn users_without_two_factor_log_in_with_their_password(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    log_in(&app, "taylor@laravel.com")
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_correct_password_leads_to_the_challenge_instead_of_logging_in(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let _taylor = user_with_two_factor("taylor@laravel.com").await?;

    log_in(&app, "taylor@laravel.com")
        .await
        .assert_redirect_to("/two-factor-challenge")
        .assert_guest();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_current_code_completes_the_login(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, setup) = user_with_two_factor("taylor@laravel.com").await?;
    app.travel(30.seconds());
    let login = log_in(&app, "taylor@laravel.com").await;

    let response = app
        .post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", current_code(&setup)?.as_str())])
        .await;

    response.assert_redirect_to("/").assert_authenticated_as(&user);
    app.get("/dashboard").with_cookies_from(&response).await.assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn codes_still_work_after_the_account_name_gains_a_colon(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (mut user, setup) = user_with_two_factor("taylor@laravel.com").await?;
    laravel::model::update!(user {
        email: "taylor:admin@laravel.com"
    })
    .await?;
    app.travel(30.seconds());
    let login = log_in(&app, "taylor:admin@laravel.com").await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", current_code(&setup)?.as_str())])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_session_planted_before_the_password_cannot_answer_the_challenge(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (_, setup) = user_with_two_factor("taylor@laravel.com").await?;
    app.travel(30.seconds());
    let planted = log_in(&app, "nobody@laravel.com").await;

    app.post("/login")
        .with_cookies_from(&planted)
        .form([("email", "taylor@laravel.com"), ("password", "password")])
        .await
        .assert_redirect_to("/two-factor-challenge");

    app.post("/two-factor-challenge")
        .with_cookies_from(&planted)
        .header("accept", "application/json")
        .form([("code", current_code(&setup)?.as_str())])
        .await
        .assert_unauthorized()
        .assert_guest();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_wrong_code_is_rejected(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let _taylor = user_with_two_factor("taylor@laravel.com").await?;
    let login = log_in(&app, "taylor@laravel.com").await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .from("/two-factor-challenge")
        .form([("code", "000000")])
        .await
        .assert_redirect_back_with_errors(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_code_is_accepted_only_once(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (_, setup) = user_with_two_factor("taylor@laravel.com").await?;

    let login = log_in(&app, "taylor@laravel.com").await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", current_code(&setup)?.as_str())])
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_code_from_before_one_already_used_is_rejected(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, setup) = user_with_two_factor("taylor@laravel.com").await?;
    app.travel(30.seconds());
    let now = laravel::now().timestamp().as_second();

    let first = log_in(&app, "taylor@laravel.com").await;
    app.post("/two-factor-challenge")
        .with_cookies_from(&first)
        .form([("code", code_at(&setup, now + 30)?.as_str())])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    let second = log_in(&app, "taylor@laravel.com").await;
    app.post("/two-factor-challenge")
        .with_cookies_from(&second)
        .header("accept", "application/json")
        .form([("code", code_at(&setup, now)?.as_str())])
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_code_from_long_ago_is_rejected(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (_, setup) = user_with_two_factor("taylor@laravel.com").await?;
    let old = code_at(&setup, laravel::now().timestamp().as_second() - 300)?;
    let login = log_in(&app, "taylor@laravel.com").await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .header("accept", "application/json")
        .form([("code", old.as_str())])
        .await
        .assert_invalid(&["code"]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_recovery_code_completes_the_login(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, setup) = user_with_two_factor("taylor@laravel.com").await?;
    let login = log_in(&app, "taylor@laravel.com").await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("recovery_code", setup.recovery_codes()[0].as_str())])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    assert_eq!(two_factor::remaining_recovery_codes(&user).await?, 7);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_used_recovery_code_is_rejected(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (_, setup) = user_with_two_factor("taylor@laravel.com").await?;
    let code = setup.recovery_codes()[0].as_str();

    let first = log_in(&app, "taylor@laravel.com").await;
    app.post("/two-factor-challenge")
        .with_cookies_from(&first)
        .form([("recovery_code", code)])
        .await
        .assert_redirect_to("/");

    let second = log_in(&app, "taylor@laravel.com").await;
    app.post("/two-factor-challenge")
        .with_cookies_from(&second)
        .header("accept", "application/json")
        .form([("recovery_code", code)])
        .await
        .assert_invalid(&["recovery_code"])
        .assert_guest();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn another_users_recovery_code_is_rejected(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let _taylor = user_with_two_factor("taylor@laravel.com").await?;
    let (_, abigail) = user_with_two_factor("abigail@laravel.com").await?;
    let login = log_in(&app, "taylor@laravel.com").await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .header("accept", "application/json")
        .form([("recovery_code", abigail.recovery_codes()[0].as_str())])
        .await
        .assert_invalid(&["recovery_code"]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn repeated_wrong_codes_are_throttled(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (_, setup) = user_with_two_factor("taylor@laravel.com").await?;
    app.travel(30.seconds());
    let login = log_in(&app, "taylor@laravel.com").await;

    for _ in 0..5 {
        app.post("/two-factor-challenge")
            .with_cookies_from(&login)
            .header("accept", "application/json")
            .form([("code", "000000")])
            .await
            .assert_unprocessable();
    }

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .header("accept", "application/json")
        .form([("code", current_code(&setup)?.as_str())])
        .await
        .assert_too_many_requests()
        .assert_error::<TooManyAttempts>();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn concurrent_wrong_answers_cannot_outrun_the_throttle(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let _taylor = user_with_two_factor("taylor@laravel.com").await?;
    let login = log_in(&app, "taylor@laravel.com").await;

    let answers = (0..10).map(|_| {
        app.post("/two-factor-challenge")
            .with_cookies_from(&login)
            .header("accept", "application/json")
            .form([("recovery_code", "wrong-guess")])
            .into_future()
    });
    let responses = futures_util::future::join_all(answers).await;

    let throttled = responses.iter().filter(|response| response.status() == 429).count();
    assert_eq!(throttled, 5);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn middleware_given_to_the_challenge_route_runs(app: Application) {
    let answer = || {
        app.post("/throttled/two-factor-challenge")
            .header("accept", "application/json")
            .form([("code", "123456")])
    };

    answer().await.assert_unauthorized();
    answer().await.assert_too_many_requests();
}

#[laravel::test(app = common::create)]
async fn an_answer_without_a_code_fails_validation_without_using_an_attempt(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, setup) = user_with_two_factor("taylor@laravel.com").await?;
    app.travel(30.seconds());
    let login = log_in(&app, "taylor@laravel.com").await;

    for _ in 0..6 {
        app.post("/two-factor-challenge")
            .with_cookies_from(&login)
            .header("accept", "application/json")
            .form([("code", "")])
            .await
            .assert_invalid(&["code", "recovery_code"]);
    }

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", current_code(&setup)?.as_str())])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_answer_with_both_kinds_of_code_fails_validation(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (_, setup) = user_with_two_factor("taylor@laravel.com").await?;
    app.travel(30.seconds());
    let login = log_in(&app, "taylor@laravel.com").await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .header("accept", "application/json")
        .form([
            ("code", current_code(&setup)?.as_str()),
            ("recovery_code", setup.recovery_codes()[0].as_str()),
        ])
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_challenge_needs_a_pending_login(app: Application) {
    app.post("/two-factor-challenge")
        .header("accept", "application/json")
        .form([("code", "123456")])
        .await
        .assert_unauthorized()
        .assert_error::<TwoFactorError>();
}
