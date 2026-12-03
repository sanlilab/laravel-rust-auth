//! The test application, and a browser that holds a software passkey.

use laravel::auth::{Auth, Authenticatable, Authenticate, RememberToken};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::PasswordHash;
use laravel::model::{create, model};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel_passkeys::{PasskeyUser, PasskeysServiceProvider, handlers};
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

/// Where a test application serves the passkey routes. Every path is the application's choice.
#[derive(Clone, Copy)]
pub(crate) struct Paths {
    pub(crate) registration_options: &'static str,
    pub(crate) passkeys: &'static str,
    pub(crate) passkey: &'static str,
    pub(crate) login_options: &'static str,
    pub(crate) login: &'static str,
}

pub(crate) const PATHS: Paths = Paths {
    registration_options: "/passkeys/options",
    passkeys: "/passkeys",
    passkey: "/passkeys/{passkey}",
    login_options: "/passkeys/login/options",
    login: "/passkeys/login",
};

/// Serves the crate's handlers at the paths, as an application registers them.
pub(crate) fn passkey_routes(route: &mut Router, paths: Paths) {
    route.middleware(Authenticate).group(|route| {
        route.post(paths.registration_options, handlers::options::<User>);
        route.post(paths.passkeys, handlers::store::<User>);
        route.get(paths.passkeys, handlers::index::<User>);
        route.delete(paths.passkey, handlers::destroy::<User>);
    });
    route.post(paths.login_options, handlers::login_options);
    route.post(paths.login, handlers::login::<User>);
}

pub(crate) fn configure() -> ApplicationBuilder {
    base().with_routing(|routing, _| {
        routing.web(|route| {
            passkey_routes(route, PATHS);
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
    paths: Paths,
    authenticator: SoftPasskey,
    user_handle: Option<String>,
    credential_id: Option<String>,
}

impl Browser {
    pub(crate) fn new() -> Self {
        Self::at(PATHS)
    }

    /// A browser for an application that serves the passkey routes at the paths.
    pub(crate) fn at(paths: Paths) -> Self {
        Self {
            paths,
            authenticator: SoftPasskey::new(true),
            user_handle: None,
            credential_id: None,
        }
    }

    /// Registers a passkey for the logged-in user, returning the response that stored it.
    pub(crate) async fn register(
        &mut self,
        app: &Application,
        user: &User,
        name: &str,
    ) -> laravel::Result<TestResponse> {
        let options = app
            .post(self.paths.registration_options)
            .acting_as(user)
            .header("accept", "application/json")
            .await;
        options.assert_ok();
        let credential = self.create(&options.json())?;

        Ok(app
            .post(self.paths.passkeys)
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
        let mut credential = as_browser_json(serde_json::to_value(credential)?);
        credential["response"]["transports"] = json!(["usb", "smart-card"]);
        credential["clientExtensionResults"] = json!({ "credProps": { "rk": true } });
        credential["response"]["authenticatorData"] = json!(UNREAD);
        credential["response"]["publicKey"] = json!(UNREAD);
        credential["response"]["publicKeyAlgorithm"] = json!(-7);

        self.user_handle = options["publicKey"]["user"]["id"].as_str().map(str::to_owned);
        self.credential_id = credential["rawId"].as_str().map(str::to_owned);

        Ok(credential)
    }

    /// Starts a login and signs its challenge, returning the session's cookies and the credential.
    pub(crate) async fn sign_in(&mut self, app: &Application) -> laravel::Result<(TestResponse, Value)> {
        let options = app
            .post(self.paths.login_options)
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
        let mut credential = as_browser_json(serde_json::to_value(credential)?);
        credential["response"]["userHandle"] = json!(self.user_handle);

        Ok(credential)
    }

    /// Logs in with the passkey, returning the response to the login.
    pub(crate) async fn log_in(&mut self, app: &Application) -> laravel::Result<TestResponse> {
        let (options, credential) = self.sign_in(app).await?;

        Ok(app
            .post(self.paths.login)
            .with_cookies_from(&options)
            .json(json!({ "credential": credential }))
            .await)
    }
}

/// Base64url for fields of `toJSON()`'s output that the server doesn't read.
const UNREAD: &str = "AAAA";

/// Reshapes `webauthn-rs`'s serialization of a credential into what a browser's
/// `PublicKeyCredential.toJSON()` returns: the extension results under their spec name, and the
/// authenticator's attachment.
fn as_browser_json(mut credential: Value) -> Value {
    let results = credential
        .as_object_mut()
        .and_then(|credential| credential.remove("extensions"))
        .unwrap_or_else(|| json!({}));
    credential["clientExtensionResults"] = results;
    credential["authenticatorAttachment"] = json!("cross-platform");

    credential
}

fn origin() -> laravel::Result<Url> {
    Ok(Url::parse(ORIGIN)?)
}
