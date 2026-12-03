//! How a passkey login meets two-factor authentication, with the `two-factor` feature.

#[expect(
    dead_code,
    reason = "two-factor tests log in but don't register through the API, so some helpers stay unused"
)]
mod common;

use laravel::auth::Authenticate;
use laravel::testing::prelude::*;
use laravel_passkeys::PasskeyRoutes;
use laravel_two_factor::{self as two_factor, handlers};

use common::{Browser, User, user};

fn with_two_factor() -> Application {
    common::base()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.passkeys_with_two_factor::<User>();
                route.post("/two-factor-challenge", handlers::login::<User>);
                route.get("/whoami", common::whoami).middleware(Authenticate);
            });
        })
        .create()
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

#[laravel::test(app = with_two_factor)]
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

#[laravel::test(app = with_two_factor)]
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

async fn enable_two_factor(user: &User) -> laravel::Result<String> {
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
