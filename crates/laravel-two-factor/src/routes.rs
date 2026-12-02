use std::fmt;

use laravel::http::{IntoMiddleware, MiddlewareGroup};
use laravel::routing::Router;

use crate::handlers;
use crate::user::TwoFactorAuthenticatable;

mod sealed {
    #[expect(
        unnameable_types,
        reason = "sealed: only the framework's Router registers the two-factor routes"
    )]
    pub trait Sealed {}

    impl Sealed for laravel::routing::Router {}
}

/// Adds the two-factor challenge route to a router.
///
/// The trait is sealed: only [`Router`] implements it.
pub trait TwoFactorRoutes: sealed::Sealed {
    /// Registers `POST /two-factor-challenge`, which [`handlers::login`] handles. Register it
    /// with your `web` routes, for guests. The route is registered at the end of the statement,
    /// so you can give it middleware first:
    ///
    /// ```no_run
    /// # mod app {
    /// # use laravel::auth::{Authenticatable, RememberToken};
    /// # use laravel::hash::PasswordHash;
    /// # use laravel::model::model;
    /// # #[model]
    /// # #[derive(Authenticatable)]
    /// # pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
    /// # impl laravel_two_factor::TwoFactorAuthenticatable for User {
    /// #     const TWO_FACTOR_TYPE: &'static str = "user";
    /// #     fn two_factor_account(&self) -> String { self.email.clone() }
    /// #     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
    /// # }
    /// # }
    /// # use app::User;
    /// use laravel::http::middleware::Throttle;
    /// use laravel::prelude::*;
    /// use laravel_two_factor::TwoFactorRoutes;
    ///
    /// pub fn routes(route: &mut Router) {
    ///     route
    ///         .two_factor_challenge::<User>()
    ///         .middleware(Throttle::per_minute(10));
    /// }
    /// ```
    fn two_factor_challenge<U: TwoFactorAuthenticatable>(&mut self) -> PendingTwoFactorRoutes<'_>;
}

impl TwoFactorRoutes for Router {
    fn two_factor_challenge<U: TwoFactorAuthenticatable>(&mut self) -> PendingTwoFactorRoutes<'_> {
        PendingTwoFactorRoutes {
            router: self,
            middleware: MiddlewareGroup::new(),
            register: register::<U>,
        }
    }
}

/// The two-factor routes, from [`TwoFactorRoutes`]. They're registered when this value drops, at
/// the end of the statement that asked for them, so you can add middleware to them first.
pub struct PendingTwoFactorRoutes<'a> {
    router: &'a mut Router,
    middleware: MiddlewareGroup,
    register: fn(&mut Router, MiddlewareGroup),
}

impl PendingTwoFactorRoutes<'_> {
    /// Adds middleware to the routes, such as a [`Throttle`](laravel::http::middleware::Throttle).
    pub fn middleware(&mut self, middleware: impl IntoMiddleware) -> &mut Self {
        self.middleware.append(middleware);
        self
    }
}

impl Drop for PendingTwoFactorRoutes<'_> {
    fn drop(&mut self) {
        let middleware = std::mem::take(&mut self.middleware);
        (self.register)(self.router, middleware);
    }
}

impl fmt::Debug for PendingTwoFactorRoutes<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PendingTwoFactorRoutes")
            .field("middleware", &self.middleware.names().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

fn register<U: TwoFactorAuthenticatable>(route: &mut Router, middleware: MiddlewareGroup) {
    route.middleware(middleware).group(|route| {
        route.post("/two-factor-challenge", handlers::login::<U>);
    });
}
