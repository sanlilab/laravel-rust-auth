//! How a passkey login meets two-factor authentication: the application composes the two.

#[expect(
    dead_code,
    reason = "two-factor tests log in but don't register through the API, so some helpers stay unused"
)]
mod common;

use laravel::auth::{Auth, Authenticate};
use laravel::testing::prelude::*;
use laravel::validation::ValidRequest;
use laravel_passkeys::{LoginCredential, LoginResponse};
use laravel_two_factor::{self as two_factor, handlers};

use common::{Browser, PATHS, User, user};

#[laravel::input]
#[validate(anyone)]
struct PasskeyLogin {
    credential: LoginCredential,
    #[serde(default)]
    remember: bool,
}

/// The application's passkey login, which asks users with two-factor authentication for a code.
async fn passkey_login(
    auth: Auth<User>,
    session: Session,
    login: ValidRequest<PasskeyLogin>,
) -> laravel::Result<Json<LoginResponse>> {
    let user: User = laravel_passkeys::verify_login(&session, login.request(), &login.credential).await?;

    if two_factor::is_enabled(&user).await? {
        two_factor::challenge(&user).remember(login.remember).start(&session)?;
        return Ok(Json(LoginResponse::two_factor_challenge()));
    }
    auth.login(&user).remember(login.remember).await?;

    Ok(Json(LoginResponse::logged_in()))
}

fn with_two_factor() -> Application {
    common::base()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.middleware(Authenticate).group(|route| {
                    route.post(PATHS.registration_options, laravel_passkeys::handlers::options::<User>);
                    route.post(PATHS.passkeys, laravel_passkeys::handlers::store::<User>);
                });
                route.post(PATHS.login_options, laravel_passkeys::handlers::login_options);
                route.post(PATHS.login, passkey_login);
                route.post("/two-factor-challenge", handlers::login::<User>);
            });
        })
        .create()
}

#[laravel::test(app = common::create)]
async fn the_crates_login_handler_skips_the_two_factor_challenge(app: Application) -> laravel::Result<()> {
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
async fn an_application_may_still_ask_for_the_two_factor_code(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = user("taylor@laravel.com").await?;
    let secret = enable_two_factor(&user).await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();
    app.travel(30.seconds());

    let login = browser.log_in(&app).await?;
    login.assert_ok().assert_guest();
    assert_eq!(login.json(), json!({ "two_factor": true }));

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

    let login = browser.log_in(&app).await?;
    login.assert_ok().assert_authenticated_as(&user);
    assert_eq!(login.json(), json!({ "two_factor": false }));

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
