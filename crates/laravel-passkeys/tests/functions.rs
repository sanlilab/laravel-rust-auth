//! The crate's functions, called from handlers the application writes itself, at paths it
//! chooses. The ceremony's rules hold without the crate's handlers.

#[expect(
    dead_code,
    reason = "these tests serve their own handlers, so the default application and its helpers stay unused"
)]
mod common;

use laravel::auth::{Auth, Authenticate};
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::validation::ValidRequest;
use laravel_passkeys::{
    self as passkeys, LoginCredential, LoginOptions, PasskeyError, RegisteredPasskey, RegistrationCredential,
    RegistrationOptions,
};

use common::{Browser, Paths, User, user};

const PATHS: Paths = Paths {
    registration_options: "/account/security/passkey-options",
    passkeys: "/account/security/passkeys",
    passkey: "/account/security/passkeys/{passkey}",
    login_options: "/sign-in/passkey-options",
    login: "/sign-in/passkey",
};

/// The body the application's settings page posts. The credential is a field like any other.
#[laravel::input]
#[validate(authenticated)]
struct NewPasskey {
    #[validate(required, max_length(100))]
    name: String,
    credential: RegistrationCredential,
}

/// The body the application's login page posts.
#[laravel::input]
#[validate(anyone)]
struct PasskeyLogin {
    credential: LoginCredential,
    #[serde(default)]
    remember: bool,
}

async fn registration_options(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Json<RegistrationOptions>> {
    Ok(Json(passkeys::registration_options(&user, &session).await?))
}

async fn add_passkey(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<NewPasskey>,
) -> laravel::Result<Json<RegisteredPasskey>> {
    Ok(Json(
        passkeys::register(&user, &session, &form.name, &form.credential).await?,
    ))
}

/// The same, reading the body with `Json<T>`, which deserializes without running the rules.
async fn add_passkey_from_json(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Json(form): Json<NewPasskey>,
) -> laravel::Result<Json<RegisteredPasskey>> {
    Ok(Json(
        passkeys::register(&user, &session, &form.name, &form.credential).await?,
    ))
}

async fn login_options(session: Session, request: Request) -> laravel::Result<Json<LoginOptions>> {
    Ok(Json(passkeys::login_options(&session, &request).await?))
}

/// `verify_login` counts attempts per client, so it takes the request along with the input.
async fn sign_in(auth: Auth<User>, session: Session, login: ValidRequest<PasskeyLogin>) -> laravel::Result<String> {
    let user: User = passkeys::verify_login(&session, login.request(), &login.credential).await?;
    auth.login(&user).remember(login.remember).await?;

    Ok(user.email)
}

/// Verifies the passkey and names its owner, without logging anyone in.
async fn identify(session: Session, login: ValidRequest<PasskeyLogin>) -> laravel::Result<String> {
    let user: User = passkeys::verify_login(&session, login.request(), &login.credential).await?;

    Ok(user.email)
}

fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.post(PATHS.registration_options, registration_options);
        route.post(PATHS.passkeys, add_passkey);
        route.post("/account/security/passkeys-from-json", add_passkey_from_json);
    });
    route.post(PATHS.login_options, login_options);
    route.post(PATHS.login, sign_in);
    route.post("/identify", identify);
}

fn create() -> Application {
    common::base()
        .with_routing(|routing, _| {
            routing.web(routes);
        })
        .create()
}

async fn identify_with(app: &Application, options: &TestResponse, credential: &serde_json::Value) -> TestResponse {
    app.post("/identify")
        .with_cookies_from(options)
        .header("accept", "application/json")
        .json(json!({ "credential": credential }))
        .await
}

#[laravel::test(app = create)]
async fn an_application_handler_registers_a_passkey(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    Browser::at(PATHS)
        .register(&app, &user, "  Work laptop  ")
        .await?
        .assert_ok()
        .assert_json(json!({ "name": "Work laptop" }));

    let stored = passkeys::passkeys(&user).await?;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].name, "Work laptop");

    Ok(())
}

#[laravel::test(app = create)]
async fn a_credential_reads_from_a_json_body_too(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let options = app.post(PATHS.registration_options).acting_as(&user).await;
    let credential = Browser::at(PATHS).create(&options.json())?;

    app.post("/account/security/passkeys-from-json")
        .acting_as(&user)
        .with_cookies_from(&options)
        .json(json!({ "name": "MacBook", "credential": credential }))
        .await
        .assert_ok()
        .assert_json(json!({ "name": "MacBook" }));

    Ok(())
}

#[laravel::test(app = create)]
async fn a_credential_that_isnt_webauthn_json_fails_validation(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let options = app.post(PATHS.registration_options).acting_as(&user).await;

    app.post(PATHS.passkeys)
        .acting_as(&user)
        .with_cookies_from(&options)
        .header("accept", "application/json")
        .json(json!({ "name": "MacBook", "credential": { "id": "AAAA", "type": "public-key" } }))
        .await
        .assert_invalid(&["credential.rawId", "credential.response"]);
    app.assert_database_empty("passkeys").await;

    Ok(())
}

#[laravel::test(app = create)]
async fn a_registration_belongs_to_the_user_who_asked_for_its_options(app: Application) -> laravel::Result<()> {
    let taylor = user("taylor@laravel.com").await?;
    let abigail = user("abigail@laravel.com").await?;
    let options = app.post(PATHS.registration_options).acting_as(&taylor).await;
    let credential = Browser::at(PATHS).create(&options.json())?;

    app.post(PATHS.passkeys)
        .acting_as(&abigail)
        .with_cookies_from(&options)
        .json(json!({ "name": "MacBook", "credential": credential }))
        .await
        .assert_unprocessable()
        .assert_error_where(|error: &PasskeyError| matches!(error, PasskeyError::NoCeremony));
    app.assert_database_empty("passkeys").await;

    Ok(())
}

#[laravel::test(app = create)]
async fn verifying_a_login_names_the_owner_without_logging_them_in(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::at(PATHS);
    browser.register(&app, &user, "MacBook").await?.assert_ok();
    let (options, credential) = browser.sign_in(&app).await?;

    identify_with(&app, &options, &credential)
        .await
        .assert_ok()
        .assert_see("taylor@laravel.com")
        .assert_guest();

    Ok(())
}

#[laravel::test(app = create)]
async fn the_application_logs_the_owner_in_itself(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::at(PATHS);
    browser.register(&app, &user, "MacBook").await?.assert_ok();

    browser
        .log_in(&app)
        .await?
        .assert_ok()
        .assert_see("taylor@laravel.com")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test(app = create)]
async fn a_login_ceremony_works_once(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::at(PATHS);
    browser.register(&app, &user, "MacBook").await?.assert_ok();
    let (options, credential) = browser.sign_in(&app).await?;

    identify_with(&app, &options, &credential).await.assert_ok();

    identify_with(&app, &options, &credential)
        .await
        .assert_unprocessable()
        .assert_error_where(|error: &PasskeyError| matches!(error, PasskeyError::NoCeremony));

    Ok(())
}

#[laravel::test(app = create)]
async fn a_passkey_answered_with_another_user_handle_is_rejected(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::at(PATHS);
    browser.register(&app, &user, "MacBook").await?.assert_ok();
    let (options, mut credential) = browser.sign_in(&app).await?;
    credential["response"]["userHandle"] = json!("AAAAAAAAAAAAAAAAAAAAAA");

    identify_with(&app, &options, &credential)
        .await
        .assert_unprocessable()
        .assert_error_where(|error: &PasskeyError| matches!(error, PasskeyError::Rejected(_)));

    Ok(())
}

#[laravel::test(app = create)]
async fn asking_for_login_options_is_throttled(app: Application) {
    for _ in 0..30 {
        app.post(PATHS.login_options).await.assert_ok();
    }

    app.post(PATHS.login_options)
        .await
        .assert_too_many_requests()
        .assert_error::<TooManyAttempts>();
}

#[laravel::test(app = create)]
async fn verifying_logins_is_throttled(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::at(PATHS);
    browser.register(&app, &user, "MacBook").await?.assert_ok();
    let (_, credential) = browser.sign_in(&app).await?;
    let answer = || app.post("/identify").json(json!({ "credential": credential }));

    for _ in 0..10 {
        answer().await.assert_unprocessable();
    }

    answer()
        .await
        .assert_too_many_requests()
        .assert_error::<TooManyAttempts>();

    Ok(())
}
