//! Optional thin handlers over the crate's functions, answering in JSON.
//!
//! The crate registers no routes. Serve these handlers at the paths you choose, in your `web`
//! routes, because a ceremony keeps its ID in the session. Each one reads the request, calls one
//! function, and answers in the JSON the guides describe, which `@sanlilab/laravel-passkeys` or
//! any other WebAuthn client speaks. To do work of your own around a ceremony, write the handler
//! around the function instead.
//!
//! Wrap the four handlers that manage the logged-in user's passkeys in `Authenticate`, and limit
//! the two login handlers with a `Throttle` across all clients if you want one. The paths here are
//! the application's:
//!
//! ```no_run
//! # mod app {
//! # use laravel::auth::{Authenticatable, RememberToken};
//! # use laravel::hash::PasswordHash;
//! # use laravel::model::model;
//! # #[model]
//! # #[derive(Authenticatable)]
//! # pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
//! # impl laravel_passkeys::PasskeyUser for User {
//! #     const PASSKEY_TYPE: &'static str = "user";
//! #     fn passkey_username(&self) -> String { self.email.clone() }
//! #     async fn find_for_passkey(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
//! # }
//! # }
//! # use app::User;
//! use laravel::auth::Authenticate;
//! use laravel::http::middleware::Throttle;
//! use laravel::prelude::*;
//! use laravel_passkeys::handlers;
//!
//! pub fn routes(route: &mut Router) {
//!     route.middleware(Authenticate).group(|route| {
//!         route.post("/user/passkeys/options", handlers::options::<User>);
//!         route.post("/user/passkeys", handlers::store::<User>);
//!         route.get("/user/passkeys", handlers::index::<User>);
//!         route.delete("/user/passkeys/{passkey}", handlers::destroy::<User>);
//!     });
//!     route
//!         .middleware(Throttle::per_minute(600).bucket("passkey-login").global())
//!         .group(|route| {
//!             route.post("/login/passkey/options", handlers::login_options);
//!             route.post("/login/passkey", handlers::login::<User>);
//!         });
//! }
//! ```
//!
//! The management handlers take the user from `Authenticated`, so a guest gets the framework's
//! unauthenticated response even on a route without `Authenticate`, and nothing runs for them.
//! `route:list` names each route by its handler, and
//! `route!(laravel_passkeys::handlers::index::<User>)` links to one.

use laravel::auth::{Auth, Authenticated};
use laravel::http::{Created, Json, NoContent, Request};
use laravel::routing::Params;
use laravel::session::Session;

use crate::credential::RegisteredPasskey;
use crate::login::{LoginCredential, LoginOptions, LoginResponse};
use crate::registration::{RegistrationCredential, RegistrationOptions};
use crate::user::PasskeyUser;

/// The body [`store`] reads: `{ "name": "...", "credential": ... }`. `store` takes the user from
/// `Authenticated<U>`, of the route's own user type, so the body asks for nobody more.
#[laravel::input]
#[validate(anyone)]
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
/// A passkey proves both possession of a device and the user's biometric or PIN, so this login
/// skips any two-factor challenge. To ask for a code anyway, write the login handler around
/// [`verify_login`](crate::verify_login) yourself.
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

    Ok(Json(LoginResponse::logged_in()))
}
