//! The test application, and a browser that holds a software passkey.

use laravel::auth::{Auth, Authenticatable, Authenticate, RememberToken};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::PasswordHash;
use laravel::model::{create, model};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel_passkeys::{PasskeyRoutes, PasskeyUser, PasskeysServiceProvider};
#[cfg(feature = "two-factor")]
use laravel_two_factor::{TwoFactorAuthenticatable, TwoFactorServiceProvider};
use serde_json::Value;
use webauthn_authenticator_rs::WebauthnAuthenticator;
use webauthn_authenticator_rs::prelude::{CreationChallengeResponse, RequestChallengeResponse, Url};
use webauthn_authenticator_rs::softpasskey::SoftPasskey;

pub(crate) const ORIGIN: &str = "http://localhost";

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

impl PasskeyUser for User {
    const PASSKEY_TYPE: &'static str = "user";

    fn passkey_username(&self) -> String {
        self.email.clone()
    }

    async fn find_for_passkey(id: i64) -> laravel::Result<Option<Self>> {
        Ok(Self::find(id).await?.filter(|user| !user.suspended))
    }
}

#[cfg(feature = "two-factor")]
impl TwoFactorAuthenticatable for User {
    const TWO_FACTOR_TYPE: &'static str = "user";

    fn two_factor_account(&self) -> String {
        self.email.clone()
    }

    async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> {
        Self::find(id).await
    }
}

pub(crate) async fn whoami(auth: Auth<User>) -> laravel::Result<String> {
    Ok(auth.user().await?.map_or_default(|user| user.email))
}

pub(crate) fn base() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("DATABASE_URL", database_url())
        .with_env("APP_URL", ORIGIN)
        .with_providers(|providers| {
            providers.add(PasskeysServiceProvider);
            #[cfg(feature = "two-factor")]
            providers.add(TwoFactorServiceProvider);
        })
        .with_migrations(laravel::db::migrations!("tests/migrations"))
        .with_auth(|auth, _| {
            auth.session::<laravel::model::Users<User>>();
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

pub(crate) fn configure() -> ApplicationBuilder {
    base().with_routing(|routing, _| {
        routing.web(|route| {
            route.passkeys::<User>();
            route.get("/whoami", whoami).middleware(Authenticate);
        });
    })
}

pub(crate) fn create() -> Application {
    configure().create()
}

/// Sessions in an encrypted cookie, the framework's default driver. An old cookie still holds
/// what the session held when it was sent, so a client can send it again.
pub(crate) fn with_cookie_sessions() -> Application {
    configure().with_env("SESSION_DRIVER", "cookie").create()
}

/// The `database` cache store, so a test can count the entries the routes leave in the cache.
pub(crate) fn with_database_cache() -> Application {
    configure().with_env("CACHE_STORE", "database").create()
}

/// Every entry in the cache: ceremonies and rate limit counts alike.
pub(crate) async fn cache_entries() -> laravel::Result<u64> {
    laravel::db::table("cache").count().await
}

pub(crate) async fn user(email: &str) -> laravel::Result<User> {
    create!(User {
        email,
        password: "password"
    })
    .await
}

/// A browser with a software authenticator that keeps one passkey, as a phone or laptop would.
pub(crate) struct Browser {
    authenticator: SoftPasskey,
    user_handle: Option<String>,
    credential_id: Option<String>,
}

impl Browser {
    pub(crate) fn new() -> Self {
        Self {
            authenticator: SoftPasskey::new(true),
            user_handle: None,
            credential_id: None,
        }
    }

    /// Registers a passkey for the logged-in user, returning the response to `POST /passkeys`.
    pub(crate) async fn register(
        &mut self,
        app: &Application,
        user: &User,
        name: &str,
    ) -> laravel::Result<TestResponse> {
        let options = app
            .post("/passkeys/options")
            .acting_as(user)
            .header("accept", "application/json")
            .await;
        options.assert_ok();
        let credential = self.create(&options.json())?;

        Ok(app
            .post("/passkeys")
            .acting_as(user)
            .with_cookies_from(&options)
            .json(json!({ "name": name, "credential": credential }))
            .await)
    }

    /// Answers registration options the way `navigator.credentials.create` would. The software
    /// authenticator refuses to create resident keys, so the browser asks it for a plain
    /// credential and keeps the user handle itself, for `get`.
    pub(crate) fn create(&mut self, options: &Value) -> laravel::Result<Value> {
        let mut plain = options.clone();
        plain["publicKey"]["authenticatorSelection"]["requireResidentKey"] = json!(false);
        let parsed: CreationChallengeResponse = serde_json::from_value(plain)?;
        let credential = self
            .authenticator
            .do_registration(origin()?, parsed)
            .map_err(|error| laravel::Error::msg(format!("{error:?}")))?;
        let credential = serde_json::to_value(credential)?;

        self.user_handle = options["publicKey"]["user"]["id"].as_str().map(str::to_owned);
        self.credential_id = credential["rawId"].as_str().map(str::to_owned);

        Ok(credential)
    }

    /// Starts a login and signs its challenge, returning the session's cookies and the credential.
    pub(crate) async fn sign_in(&mut self, app: &Application) -> laravel::Result<(TestResponse, Value)> {
        let options = app
            .post("/passkeys/login/options")
            .header("accept", "application/json")
            .await;
        options.assert_ok();
        let credential = self.get(&options.json())?;

        Ok((options, credential))
    }

    /// Answers login options the way `navigator.credentials.get` does with a discoverable
    /// passkey. The software authenticator can't keep resident keys, so the browser names its
    /// credential and returns the user handle, which a resident key would have stored.
    pub(crate) fn get(&mut self, options: &Value) -> laravel::Result<Value> {
        let mut options = options.clone();
        options["publicKey"]["allowCredentials"] = json!([{ "type": "public-key", "id": self.credential_id }]);
        let parsed: RequestChallengeResponse = serde_json::from_value(options)?;
        let credential = self
            .authenticator
            .do_authentication(origin()?, parsed)
            .map_err(|error| laravel::Error::msg(format!("{error:?}")))?;
        let mut credential = serde_json::to_value(credential)?;
        credential["response"]["userHandle"] = json!(self.user_handle);

        Ok(credential)
    }

    /// Logs in with the passkey, returning the response to `POST /passkeys/login`.
    pub(crate) async fn log_in(&mut self, app: &Application) -> laravel::Result<TestResponse> {
        let (options, credential) = self.sign_in(app).await?;

        Ok(app
            .post("/passkeys/login")
            .with_cookies_from(&options)
            .json(json!({ "credential": credential }))
            .await)
    }
}

fn origin() -> laravel::Result<Url> {
    Ok(Url::parse(ORIGIN)?)
}
