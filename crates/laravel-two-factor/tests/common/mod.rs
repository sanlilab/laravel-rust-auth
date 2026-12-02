//! The test application: a `User` with two-factor authentication, a login route, and pages
//! behind `Required`.

use laravel::auth::{Auth, Authenticatable, Authenticate, RememberToken};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::{Password, PasswordHash};
use laravel::http::middleware::Throttle;
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel::validation::invalid;
use laravel_two_factor::{
    self as two_factor, Required, Setup, TwoFactorAuthenticatable, TwoFactorRoutes, TwoFactorServiceProvider,
};

#[model]
#[derive(Authenticatable)]
pub(crate) struct User {
    pub(crate) id: i64,
    pub(crate) email: String,
    #[serde(skip)]
    pub(crate) password: PasswordHash,
    #[serde(skip)]
    pub(crate) remember_token: Option<RememberToken>,
    #[default]
    pub(crate) suspended: bool,
}

impl TwoFactorAuthenticatable for User {
    const TWO_FACTOR_TYPE: &'static str = "user";

    fn two_factor_account(&self) -> String {
        self.email.clone()
    }

    async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> {
        Self::find(id).await
    }
}

#[laravel::input]
#[validate(anyone)]
pub(crate) struct LoginForm {
    email: String,
    password: Password,
}

async fn login(auth: Auth<User>, session: Session, Valid(form): Valid<LoginForm>) -> laravel::Result<Redirect> {
    let Some(user) = auth.validate(&form.email, &form.password).await? else {
        invalid!(email => "These credentials do not match our records.");
    };

    if two_factor::is_enabled(&user).await? {
        two_factor::challenge(&user).start(&session)?;
        return Ok(Redirect::to("/two-factor-challenge"));
    }

    auth.login(&user).await?;

    Ok(Redirect::to("/"))
}

pub(crate) fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("DATABASE_URL", database_url())
        .with_providers(|providers| {
            providers.add(TwoFactorServiceProvider);
        })
        .with_migrations(laravel::db::migrations!("tests/migrations"))
        .with_auth(|auth, _| {
            auth.session::<laravel::model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/login", login);
                route.two_factor_challenge::<User>();
                route.prefix("/throttled").group(|route| {
                    route
                        .two_factor_challenge::<User>()
                        .middleware(Throttle::per_minute(1).bucket("challenge"));
                });
                route.get("/dashboard", async || "dashboard").middleware(Authenticate);
                route
                    .get("/admin", async || "admin")
                    .middleware((Authenticate, Required::<User>::new()));
                route
                    .get("/billing", async || "billing")
                    .middleware((Authenticate, Required::<User>::new().redirect_to("/settings/security")));
            });
        })
        .refresh_database()
}

/// In-memory SQLite, unless `TEST_DATABASE_URL` names a PostgreSQL or MySQL database to copy for
/// each test, such as `postgres://postgres@127.0.0.1/auth_tests`. Its own variable keeps a
/// `DATABASE_URL` exported for an application from pointing these tests at that application's
/// server.
fn database_url() -> String {
    std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| "sqlite::memory:".to_owned())
}

pub(crate) fn create() -> Application {
    configure().create()
}

pub(crate) async fn user(email: &str) -> laravel::Result<User> {
    create!(User {
        email,
        password: "password"
    })
    .await
}

/// A user who has enabled and confirmed two-factor authentication, with their setup.
pub(crate) async fn user_with_two_factor(email: &str) -> laravel::Result<(User, Setup)> {
    let user = user(email).await?;
    let setup = two_factor::enable(&user).await?;
    two_factor::confirm(&user, &current_code(&setup)?).await?;

    Ok((user, setup))
}

/// The code the user's authenticator app shows right now.
pub(crate) fn current_code(setup: &Setup) -> laravel::Result<String> {
    code_at(setup, laravel::now().timestamp().as_second())
}

pub(crate) fn code_at(setup: &Setup, unix_seconds: i64) -> laravel::Result<String> {
    let secret = totp_rs::Secret::try_from_base32(setup.setup_key().as_str())
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    let authenticator = totp_rs::Builder::new()
        .with_secret(secret)
        .with_account_name("test")
        .build()
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(authenticator.generate(u64::try_from(unix_seconds)?).to_string())
}
