use std::fmt;

use laravel::auth::Authenticate;
use laravel::http::{IntoMiddleware, MiddlewareGroup};
use laravel::routing::{Handler, Router};
#[cfg(feature = "two-factor")]
use laravel_two_factor::TwoFactorAuthenticatable;

use crate::handlers;
use crate::user::PasskeyUser;

mod sealed {
    #[expect(
        unnameable_types,
        reason = "sealed: only the framework's Router registers passkey routes"
    )]
    pub trait Sealed {}

    impl Sealed for laravel::routing::Router {}
}

/// Adds the passkey routes to a router. Register them with your `web` routes, since passkey
/// ceremonies keep their ID in the session.
///
/// | Route | Who | Handler | Does |
/// | --- | --- | --- | --- |
/// | `POST /passkeys/options` | logged in | [`handlers::options`] | Starts registering a passkey |
/// | `POST /passkeys` | logged in | [`handlers::store`] | Stores the new passkey |
/// | `GET /passkeys` | logged in | [`handlers::index`] | Lists the user's passkeys |
/// | `DELETE /passkeys/{passkey}` | logged in | [`handlers::destroy`] | Deletes one of them |
/// | `POST /passkeys/login/options` | anyone | [`handlers::login_options`] | Starts a passkey login |
/// | `POST /passkeys/login` | anyone | [`handlers::login`] | Logs the passkey's owner in |
///
/// The routes are registered at the end of the statement, so you can give them middleware
/// first, such as password confirmation on the routes that manage passkeys:
///
/// ```no_run
/// # mod app {
/// # use laravel::auth::{Authenticatable, RememberToken};
/// # use laravel::hash::PasswordHash;
/// # use laravel::model::model;
/// # #[model]
/// # #[derive(Authenticatable)]
/// # pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
/// # impl laravel_passkeys::PasskeyUser for User {
/// #     const PASSKEY_TYPE: &'static str = "user";
/// #     fn passkey_username(&self) -> String { self.email.clone() }
/// #     async fn find_for_passkey(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
/// # }
/// # }
/// # use app::User;
/// use laravel::http::middleware::Throttle;
/// use laravel::prelude::*;
/// use laravel_passkeys::PasskeyRoutes;
///
/// pub fn routes(route: &mut Router) {
///     route
///         .passkeys::<User>()
///         .login_middleware(Throttle::per_minute(10));
/// }
/// ```
///
/// The trait is sealed: only [`Router`] implements it.
pub trait PasskeyRoutes: sealed::Sealed {
    /// Registers the passkey routes. A passkey login skips the two-factor challenge.
    fn passkeys<U: PasskeyUser>(&mut self) -> PendingPasskeyRoutes<'_>;

    /// Registers the passkey routes, but a passkey login of a user with two-factor
    /// authentication enabled waits for their code, as with a password.
    #[cfg(feature = "two-factor")]
    #[cfg_attr(docsrs, doc(cfg(feature = "two-factor")))]
    fn passkeys_with_two_factor<U: PasskeyUser + TwoFactorAuthenticatable>(&mut self) -> PendingPasskeyRoutes<'_>;
}

impl PasskeyRoutes for Router {
    fn passkeys<U: PasskeyUser>(&mut self) -> PendingPasskeyRoutes<'_> {
        PendingPasskeyRoutes::new(self, |route, management, login| {
            register_management::<U>(route, management);
            register_login(route, login, handlers::login::<U>);
        })
    }

    #[cfg(feature = "two-factor")]
    fn passkeys_with_two_factor<U: PasskeyUser + TwoFactorAuthenticatable>(&mut self) -> PendingPasskeyRoutes<'_> {
        PendingPasskeyRoutes::new(self, |route, management, login| {
            register_management::<U>(route, management);
            register_login(route, login, handlers::login_with_two_factor::<U>);
        })
    }
}

/// The passkey routes, from [`PasskeyRoutes`]. They're registered when this value drops, at the
/// end of the statement that asked for them, so you can add middleware to them first.
pub struct PendingPasskeyRoutes<'a> {
    router: &'a mut Router,
    management: MiddlewareGroup,
    login: MiddlewareGroup,
    register: fn(&mut Router, MiddlewareGroup, MiddlewareGroup),
}

impl<'a> PendingPasskeyRoutes<'a> {
    fn new(router: &'a mut Router, register: fn(&mut Router, MiddlewareGroup, MiddlewareGroup)) -> Self {
        Self {
            router,
            management: MiddlewareGroup::new(),
            login: MiddlewareGroup::new(),
            register,
        }
    }

    /// Adds middleware to every passkey route.
    pub fn middleware(&mut self, middleware: impl IntoMiddleware) -> &mut Self {
        let middleware = middleware.into_group();
        self.management.append(middleware.clone());
        self.login.append(middleware);
        self
    }

    /// Adds middleware to the routes that register, list, and delete the logged-in user's
    /// passkeys. It runs after [`Authenticate`], so it may ask for the user's password again.
    pub fn management_middleware(&mut self, middleware: impl IntoMiddleware) -> &mut Self {
        self.management.append(middleware);
        self
    }

    /// Adds middleware to the two login routes, such as a
    /// [`Throttle`](laravel::http::middleware::Throttle).
    pub fn login_middleware(&mut self, middleware: impl IntoMiddleware) -> &mut Self {
        self.login.append(middleware);
        self
    }
}

impl Drop for PendingPasskeyRoutes<'_> {
    fn drop(&mut self) {
        let management = std::mem::take(&mut self.management);
        let login = std::mem::take(&mut self.login);
        (self.register)(self.router, management, login);
    }
}

impl fmt::Debug for PendingPasskeyRoutes<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PendingPasskeyRoutes")
            .field("management_middleware", &self.management.names().collect::<Vec<_>>())
            .field("login_middleware", &self.login.names().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

fn register_management<U: PasskeyUser>(route: &mut Router, middleware: MiddlewareGroup) {
    route.middleware(Authenticate).middleware(middleware).group(|route| {
        route.post("/passkeys/options", handlers::options::<U>);
        route.post("/passkeys", handlers::store::<U>);
        route.get("/passkeys", handlers::index::<U>);
        route.delete("/passkeys/{passkey}", handlers::destroy::<U>);
    });
}

fn register_login<H: Handler<T>, T: 'static>(route: &mut Router, middleware: MiddlewareGroup, login: H) {
    route.middleware(middleware).group(|route| {
        route.post("/passkeys/login/options", handlers::login_options);
        route.post("/passkeys/login", login);
    });
}
