//! A thin handler over [`pass_challenge`], for an application's challenge route.
//!
//! The crate registers no routes. Serve the handler at the path you choose, with your `web` routes,
//! or write your own handler around [`ChallengeAnswer::from_request`] and [`pass_challenge`]:
//!
//! ```no_run
//! # mod app {
//! # use laravel::auth::{Authenticatable, RememberToken};
//! # use laravel::hash::PasswordHash;
//! # use laravel::model::model;
//! # #[model]
//! # #[derive(Authenticatable)]
//! # pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
//! # impl laravel_two_factor::TwoFactorAuthenticatable for User {
//! #     const TWO_FACTOR_TYPE: &'static str = "user";
//! #     fn two_factor_account(&self) -> String { self.email.clone() }
//! #     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
//! # }
//! # }
//! # use app::User;
//! use laravel::http::middleware::Throttle;
//! use laravel::prelude::*;
//! use laravel_two_factor::handlers;
//!
//! pub fn routes(route: &mut Router) {
//!     route
//!         .post("/two-factor-challenge", handlers::login::<User>)
//!         .middleware(Throttle::per_minute(10));
//! }
//! ```
//!
//! `route:list` names the route by its handler, and
//! `route!(laravel_two_factor::handlers::login::<User>)` links to it.

use laravel::auth::Auth;
use laravel::http::{NoContent, Redirect, Request, Response};
use laravel::session::Session;

use crate::challenge::{ChallengeAnswer, pass_challenge};
use crate::config::TwoFactorConfig;
use crate::user::TwoFactorAuthenticatable;

/// Passes the session's challenge with [`pass_challenge`], then redirects a browser to
/// `TWO_FACTOR_REDIRECT`, or answers `204 No Content` to a request that expects JSON. The body
/// holds a `code` or a `recovery_code`.
///
/// # Errors
///
/// Fails as [`ChallengeAnswer::from_request`] and [`pass_challenge`] do.
pub async fn login<U: TwoFactorAuthenticatable>(
    auth: Auth<U>,
    session: Session,
    request: Request,
) -> laravel::Result<Response> {
    let answer = ChallengeAnswer::from_request(&request).await?;
    pass_challenge(&auth, &session, &answer).await?;

    if request.expects_json() {
        return Ok(Response::new(NoContent));
    }
    let redirect = laravel::config().section::<TwoFactorConfig>().redirect.clone();

    Ok(Response::new(Redirect::to(redirect)))
}
