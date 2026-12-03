//! The challenge at paths the application chooses, through the crate's handler and through a
//! handler of the application's own.

#[expect(
    dead_code,
    reason = "these tests serve their own routes, so the default application stays unused"
)]
mod common;

use laravel::auth::Auth;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::validation::invalid;
use laravel_two_factor::{self as two_factor, ChallengeAnswer, TwoFactorError, handlers};

use common::{User, current_code, user_with_two_factor};

#[laravel::input]
#[validate(anyone)]
struct Giris {
    email: String,
    password: laravel::hash::Password,
}

async fn giris(auth: Auth<User>, session: Session, Valid(form): Valid<Giris>) -> laravel::Result<Redirect> {
    let Some(user) = auth.validate(&form.email, &form.password).await? else {
        invalid!(email => "These credentials do not match our records.");
    };
    two_factor::challenge(&user).start(&session)?;

    Ok(Redirect::to("/giris/dogrulama"))
}

/// The application's own challenge handler, which decides where to go next.
async fn dogrula(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Redirect> {
    let answer = ChallengeAnswer::from_request(&request).await?;
    let user = two_factor::pass_challenge(&auth, &session, &answer).await?;

    Ok(Redirect::to(format!("/panel/{}", user.id)))
}

fn create() -> Application {
    common::base()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/giris", giris);
                route.post("/giris/dogrulama", handlers::login::<User>);
                route.post("/giris/kendi-dogrulama", dogrula);
            });
        })
        .create()
}

async fn log_in(app: &Application) -> TestResponse {
    app.post("/giris")
        .form([("email", "taylor@laravel.com"), ("password", "password")])
        .await
}

#[laravel::test(app = create)]
async fn the_handler_serves_the_challenge_at_the_applications_path(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, setup) = user_with_two_factor("taylor@laravel.com").await?;
    app.travel(30.seconds());
    let login = log_in(&app).await;
    login.assert_redirect_to("/giris/dogrulama").assert_guest();

    app.post("/giris/dogrulama")
        .with_cookies_from(&login)
        .form([("code", current_code(&setup)?.as_str())])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test(app = create)]
async fn the_applications_own_handler_passes_the_challenge(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, setup) = user_with_two_factor("taylor@laravel.com").await?;
    app.travel(30.seconds());
    let login = log_in(&app).await;

    app.post("/giris/kendi-dogrulama")
        .with_cookies_from(&login)
        .form([("recovery_code", setup.recovery_codes()[0].as_str())])
        .await
        .assert_redirect_to(format!("/panel/{}", user.id))
        .assert_authenticated_as(&user);
    assert_eq!(two_factor::remaining_recovery_codes(&user).await?, 7);

    Ok(())
}

#[laravel::test(app = create)]
async fn the_applications_own_handler_needs_a_pending_login(app: Application) {
    app.post("/giris/kendi-dogrulama")
        .header("accept", "application/json")
        .form([("code", "123456")])
        .await
        .assert_unauthorized()
        .assert_error::<TwoFactorError>();
}
