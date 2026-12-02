//! The handlers behind the passkey routes.
//!
//! [`PasskeyRoutes`](crate::PasskeyRoutes) registers them. Register them yourself to serve them
//! under other paths, and link to them with `route!`, such as
//! `route!(laravel_passkeys::handlers::index::<User>)`. `route:list` names each route by its
//! handler, so `laravel_passkeys::handlers::index` is the route Laravel calls `passkeys.index`.

use laravel::auth::{Auth, Authenticated};
use laravel::http::{Created, Json, NoContent, Request};
use laravel::routing::Params;
use laravel::session::Session;
#[cfg(feature = "two-factor")]
use laravel_two_factor::{self as two_factor, TwoFactorAuthenticatable};

use crate::credential::RegisteredPasskey;
use crate::login::{self, LoginOptions, LoginResponse};
use crate::registration::{self, RegistrationOptions};
use crate::user::PasskeyUser;

/// `GET /passkeys`: the logged-in user's passkeys, oldest first.
///
/// # Errors
///
/// Fails when the passkeys can't be loaded.
pub async fn index<U: PasskeyUser>(
    Authenticated(user): Authenticated<U>,
) -> laravel::Result<Json<Vec<RegisteredPasskey>>> {
    Ok(Json(registration::passkeys(&user).await?))
}

/// `POST /passkeys/options`: the options the browser passes to `navigator.credentials.create`
/// to register a passkey for the logged-in user.
///
/// # Errors
///
/// Fails when the user's passkeys can't be loaded or the options can't be built.
pub async fn options<U: PasskeyUser>(
    Authenticated(user): Authenticated<U>,
    session: Session,
) -> laravel::Result<Json<RegistrationOptions>> {
    Ok(Json(registration::start(&user, &session).await?))
}

/// `POST /passkeys`: verifies the browser's new credential and stores it for the logged-in
/// user. The body is `{ "name": "...", "credential": ... }`.
///
/// # Errors
///
/// Fails with [`PasskeyError::NoCeremony`](crate::PasskeyError::NoCeremony) without
/// [`options`] for the same user first, with [`PasskeyError::Rejected`](crate::PasskeyError::Rejected)
/// when the credential doesn't verify, and with
/// [`PasskeyError::AlreadyRegistered`](crate::PasskeyError::AlreadyRegistered) when the
/// credential is already stored.
pub async fn store<U: PasskeyUser>(
    Authenticated(user): Authenticated<U>,
    session: Session,
    request: Request,
) -> laravel::Result<Created<RegisteredPasskey>> {
    let new = crate::body::read(&request)?;

    Ok(Created(registration::finish(&user, &session, new).await?))
}

/// `DELETE /passkeys/{passkey}`: deletes one of the logged-in user's passkeys. Another user's
/// passkey is a `404`.
///
/// # Errors
///
/// Fails when the passkey can't be deleted.
pub async fn destroy<U: PasskeyUser>(
    Authenticated(user): Authenticated<U>,
    Params(id): Params<i64>,
) -> laravel::Result<NoContent> {
    registration::delete(&user, id).await?;

    Ok(NoContent)
}

/// `POST /passkeys/login/options`: the options the browser passes to
/// `navigator.credentials.get` for a login with any of the user's passkeys.
///
/// # Errors
///
/// Fails with a `429` after too many requests from the client, and when the options can't be
/// built.
pub async fn login_options(session: Session, request: Request) -> laravel::Result<Json<LoginOptions>> {
    Ok(Json(login::start(&session, &request).await?))
}

/// `POST /passkeys/login`: verifies the browser's passkey and logs its owner in. The body is
/// `{ "credential": ..., "remember": false }`.
///
/// A passkey proves both possession of a device and the user's presence or biometrics, so this
/// login skips the two-factor challenge. Use `login_with_two_factor`, with the `two-factor`
/// feature, to ask for it anyway.
///
/// # Errors
///
/// Fails with [`PasskeyError::Rejected`](crate::PasskeyError::Rejected) when the passkey doesn't
/// verify, with [`PasskeyError::NoCeremony`](crate::PasskeyError::NoCeremony) without
/// [`login_options`] first, and with a `429` after too many attempts.
pub async fn login<U: PasskeyUser>(
    auth: Auth<U>,
    session: Session,
    request: Request,
) -> laravel::Result<Json<LoginResponse>> {
    let (user, remember) = login::verify::<U>(&session, &request).await?;

    auth.login(&user).remember(remember).await?;

    Ok(Json(LoginResponse::new(false)))
}

/// `POST /passkeys/login`, for apps that want a two-factor code after a passkey too: users with
/// two-factor authentication enabled get a pending challenge instead of a session.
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
    let (user, remember) = login::verify::<U>(&session, &request).await?;

    if two_factor::is_enabled(&user).await? {
        two_factor::challenge(&user).remember(remember).start(&session)?;
        return Ok(Json(LoginResponse::new(true)));
    }

    auth.login(&user).remember(remember).await?;

    Ok(Json(LoginResponse::new(false)))
}
