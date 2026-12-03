//! Thin handlers over the crate's functions, serving the JSON that `@sanlilab/laravel-passkeys`
//! sends and expects.
//!
//! Each one reads the request, calls the function named in its docs, and answers. Register them
//! yourself, under the paths you choose, or write your own handlers around the same functions.
//! [`PasskeyRoutes`](crate::PasskeyRoutes) registers them under `/passkeys`. `route:list` names
//! each route by its handler, and `route!(laravel_passkeys::handlers::index::<User>)` links to one.

use laravel::auth::{Auth, Authenticated};
use laravel::http::{Created, Json, NoContent, Request};
use laravel::routing::Params;
use laravel::session::Session;
#[cfg(feature = "two-factor")]
use laravel_two_factor::{self as two_factor, TwoFactorAuthenticatable};

use crate::credential::RegisteredPasskey;
use crate::login::{LoginCredential, LoginOptions, LoginResponse};
use crate::registration::{RegistrationCredential, RegistrationOptions};
use crate::user::PasskeyUser;

/// The body [`store`] reads: `{ "name": "...", "credential": ... }`.
#[laravel::input]
#[validate(authenticated)]
struct NewPasskey {
    name: Option<String>,
    credential: RegistrationCredential,
}

/// The body [`login`] reads: `{ "credential": ..., "remember": false }`.
#[laravel::input]
#[validate(anyone)]
struct PasskeyLogin {
    credential: LoginCredential,
    #[serde(default)]
    remember: bool,
}

/// Answers with the logged-in user's passkeys, oldest first, from [`passkeys`](crate::passkeys).
///
/// A guest gets the framework's unauthenticated response, even on a route without
/// `Authenticate`.
///
/// # Errors
///
/// Fails when the passkeys can't be loaded.
pub async fn index<U: PasskeyUser>(
    Authenticated(user): Authenticated<U>,
) -> laravel::Result<Json<Vec<RegisteredPasskey>>> {
    Ok(Json(crate::passkeys(&user).await?))
}

/// Answers with the options to register a passkey for the logged-in user, from
/// [`registration_options`](crate::registration_options). It takes no body.
///
/// A guest gets the framework's unauthenticated response, even on a route without
/// `Authenticate`.
///
/// # Errors
///
/// Fails as [`registration_options`](crate::registration_options) does.
pub async fn options<U: PasskeyUser>(
    Authenticated(user): Authenticated<U>,
    session: Session,
) -> laravel::Result<Json<RegistrationOptions>> {
    Ok(Json(crate::registration_options(&user, &session).await?))
}

/// Stores the browser's new passkey for the logged-in user with [`register`](crate::register),
/// and answers `201 Created` with it. The body is `{ "name": "...", "credential": ... }`, and
/// `name` may be left out.
///
/// A guest gets the framework's unauthenticated response, even on a route without
/// `Authenticate`.
///
/// # Errors
///
/// Fails with a `422` when the body isn't of that shape, and as [`register`](crate::register)
/// does.
pub async fn store<U: PasskeyUser>(
    Authenticated(user): Authenticated<U>,
    session: Session,
    request: Request,
) -> laravel::Result<Created<RegisteredPasskey>> {
    let body: NewPasskey = request.validate().await?;
    let name = body.name.as_deref().unwrap_or_default();

    Ok(Created(crate::register(&user, &session, name, &body.credential).await?))
}

/// Deletes the logged-in user's passkey whose key is the route's one parameter, with
/// [`delete`](crate::delete), and answers `204 No Content`.
///
/// A guest gets the framework's unauthenticated response, even on a route without
/// `Authenticate`.
///
/// # Errors
///
/// Fails with a `404` for a key that isn't one of the user's passkeys.
pub async fn destroy<U: PasskeyUser>(
    Authenticated(user): Authenticated<U>,
    Params(id): Params<i64>,
) -> laravel::Result<NoContent> {
    crate::delete(&user, id).await?;

    Ok(NoContent)
}

/// Answers with the options for a passkey login, from [`login_options`](crate::login_options).
/// It takes no body.
///
/// # Errors
///
/// Fails as [`login_options`](crate::login_options) does, with a `429` after too many requests
/// from the client.
pub async fn login_options(session: Session, request: Request) -> laravel::Result<Json<LoginOptions>> {
    Ok(Json(crate::login_options(&session, &request).await?))
}

/// Verifies the browser's passkey with [`verify_login`](crate::verify_login) and logs its owner
/// in. The body is `{ "credential": ..., "remember": false }`, and `remember` may be left out.
///
/// A passkey proves both possession of a device and the user's presence or biometrics, so this
/// login skips the two-factor challenge. Use `login_with_two_factor`, with the `two-factor`
/// feature, to ask for it anyway.
///
/// # Errors
///
/// Fails with a `422` when the body isn't of that shape, and as
/// [`verify_login`](crate::verify_login) does.
pub async fn login<U: PasskeyUser>(
    auth: Auth<U>,
    session: Session,
    request: Request,
) -> laravel::Result<Json<LoginResponse>> {
    let body: PasskeyLogin = request.validate().await?;
    let user = crate::verify_login::<U>(&session, &request, &body.credential).await?;

    auth.login(&user).remember(body.remember).await?;

    Ok(Json(LoginResponse::new(false)))
}

/// Like [`login`], but users with two-factor authentication enabled get a pending challenge
/// instead of a session.
///
/// # Errors
///
/// Fails as [`login`] does.
#[cfg(feature = "two-factor")]
#[cfg_attr(docsrs, doc(cfg(feature = "two-factor")))]
pub async fn login_with_two_factor<U: PasskeyUser + TwoFactorAuthenticatable>(
    auth: Auth<U>,
    session: Session,
    request: Request,
) -> laravel::Result<Json<LoginResponse>> {
    let body: PasskeyLogin = request.validate().await?;
    let user = crate::verify_login::<U>(&session, &request, &body.credential).await?;

    if two_factor::is_enabled(&user).await? {
        two_factor::challenge(&user).remember(body.remember).start(&session)?;
        return Ok(Json(LoginResponse::new(true)));
    }

    auth.login(&user).remember(body.remember).await?;

    Ok(Json(LoginResponse::new(false)))
}
