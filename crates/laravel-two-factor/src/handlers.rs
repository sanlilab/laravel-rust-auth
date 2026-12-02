//! The handler behind the two-factor challenge route.
//!
//! [`TwoFactorRoutes`](crate::TwoFactorRoutes) registers it. Register it yourself to serve it under
//! another path, and link to it with `route!`, such as
//! `route!(laravel_two_factor::handlers::login::<User>)`. `route:list` names the route by its
//! handler, so `laravel_two_factor::handlers::login` is the route Laravel calls `two-factor.login`.

use laravel::auth::Auth;
use laravel::http::{NoContent, Redirect, Request, Response};
use laravel::session::Session;

use crate::challenge::{ChallengeAnswer, pass_challenge};
use crate::config::TwoFactorConfig;
use crate::user::TwoFactorAuthenticatable;

/// `POST /two-factor-challenge`: passes the challenge and redirects to `TWO_FACTOR_REDIRECT`,
/// or answers `204 No Content` to JSON requests. The body holds a `code` or a `recovery_code`.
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
