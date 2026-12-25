//! The test application: a `User` model with API tokens and a few routes.

use laravel::auth::{Auth, Authenticatable, Authenticate, RememberToken};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::{Password, PasswordHash};
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel::validation::invalid;
use laravel_api_tokens::{Abilities, AccessToken, ApiTokens, ApiTokensServiceProvider, HasApiTokens};

laravel::db::migrations!(fn migrations = "tests/migrations");

#[model]
#[derive(Authenticatable)]
pub(crate) struct User {
    pub id: i64,
    pub email: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[default]
    pub suspended: bool,
}

impl HasApiTokens for User {
    const TOKENABLE_TYPE: &'static str = "user";

    async fn find_for_api_token(id: i64) -> laravel::Result<Option<Self>> {
        Ok(Self::find(id).await?.filter(|user| !user.suspended))
    }
}

/// A second user type, whose tokens share the `personal_access_tokens` table with `User`'s.
#[model]
#[derive(Authenticatable)]
pub(crate) struct Admin {
    pub id: i64,
    pub email: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
}

impl HasApiTokens for Admin {
    const TOKENABLE_TYPE: &'static str = "admin";

    async fn find_for_api_token(id: i64) -> laravel::Result<Option<Self>> {
        Self::find(id).await
    }
}

pub(crate) async fn user(email: &str) -> laravel::Result<User> {
    create!(User {
        email,
        password: "password"
    })
    .await
}

pub(crate) fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("DATABASE_URL", database_url())
        .with_providers(|providers| {
            providers.add(ApiTokensServiceProvider);
        })
        .with_services(|app| {
            app.instance(ApiTokens::<User>::new());
            app.instance(ApiTokens::<Admin>::new());
        })
        .with_migrations(migrations())
        .with_auth(|auth, _| {
            auth.session::<laravel::model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route
                    .get("/admin/me", admin_me)
                    .middleware(Authenticate::via::<ApiTokens<Admin>>());
                route.middleware(Authenticate::via::<ApiTokens<User>>()).group(|route| {
                    route.get("/me", me);
                    route
                        .get("/servers", async || "servers")
                        .middleware(Abilities::all(["servers:read"]));
                    route
                        .post("/deploys", async || "deploying")
                        .middleware(Abilities::all(["servers:read", "servers:deploy"]));
                    route
                        .delete("/servers", async || "deleted")
                        .middleware(Abilities::any(["servers:delete", "servers:admin"]));
                });
            });
            routing.web(|route| {
                route.post("/login", login);
                route
                    .get("/either/me", me)
                    .middleware(Authenticate::via::<ApiTokens<User>>().or_session());
                route
                    .get("/session-servers", async || "servers")
                    .middleware((Authenticate, Abilities::all(["servers:read"])));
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

#[laravel::input]
#[validate(anyone)]
pub(crate) struct LoginForm {
    email: String,
    password: Password,
}

async fn login(auth: Auth<User>, Valid(form): Valid<LoginForm>) -> laravel::Result<Redirect> {
    let Some(user) = auth.validate(&form.email, &form.password).await? else {
        invalid!(email => "These credentials do not match our records.");
    };
    auth.login(&user).await?;

    Ok(Redirect::to("/"))
}

async fn admin_me(Authenticated(admin): Authenticated<Admin>) -> String {
    admin.email
}

async fn me(Authenticated(user): Authenticated<User>) -> Json<serde_json::Value> {
    let token = AccessToken::current();

    Json(json!({
        "email": user.email,
        "token": token.map(|token| token.name),
    }))
}
