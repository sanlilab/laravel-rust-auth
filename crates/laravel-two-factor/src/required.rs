use std::fmt;
use std::marker::PhantomData;

use laravel::http::{Middleware, Next, Redirect, Request, Response};

use crate::error::TwoFactorError;
use crate::setup::is_enabled;
use crate::user::TwoFactorAuthenticatable;

/// Middleware that lets only users with two-factor authentication enabled through.
///
/// Put it after [`Authenticate`](laravel::auth::Authenticate). Other users get a `403`, or a
/// redirect to your setup page when you give one:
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
/// use laravel::auth::Authenticate;
/// use laravel::prelude::*;
/// use laravel_two_factor as two_factor;
///
/// pub fn routes(route: &mut Router) {
///     let required = two_factor::Required::<User>::new().redirect_to("/settings/security");
///
///     route.middleware((Authenticate, required)).group(|route| {
///         route.get("/admin", async || "Admin");
///     });
/// }
/// ```
pub struct Required<U> {
    setup_page: Option<String>,
    user: PhantomData<fn() -> U>,
}

impl<U> Required<U> {
    /// Requires two-factor authentication of users of type `U`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            setup_page: None,
            user: PhantomData,
        }
    }

    /// Redirects browsers to the page where users turn on two-factor authentication, instead
    /// of answering `403`. JSON requests still get the `403`.
    #[must_use]
    pub fn redirect_to(mut self, setup_page: impl Into<String>) -> Self {
        self.setup_page = Some(setup_page.into());
        self
    }
}

impl<U> Default for Required<U> {
    fn default() -> Self {
        Self::new()
    }
}

impl<U> Clone for Required<U> {
    fn clone(&self) -> Self {
        Self {
            setup_page: self.setup_page.clone(),
            user: PhantomData,
        }
    }
}

impl<U> fmt::Debug for Required<U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Required")
            .field("user", &std::any::type_name::<U>())
            .field("setup_page", &self.setup_page)
            .finish()
    }
}

impl<U: TwoFactorAuthenticatable> Middleware for Required<U> {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let user: Option<U> = request.user().await?;
        if let Some(user) = user
            && is_enabled(&user).await?
        {
            return Ok(next.run(request).await);
        }

        match &self.setup_page {
            Some(page) if !request.expects_json() => Ok(Response::new(Redirect::to(page.clone()))),
            _ => Err(TwoFactorError::Required.into()),
        }
    }
}
