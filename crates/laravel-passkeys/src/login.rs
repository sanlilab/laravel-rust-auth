use laravel::auth::Auth;
use laravel::http::{Json, Request};
use laravel::rate_limit::{self, Limit};
use laravel::session::Session;
use laravel_two_factor::{self as two_factor, TwoFactorAuthenticatable};
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{DiscoverableAuthentication, PublicKeyCredential, RequestChallengeResponse};

use crate::ceremony;
use crate::config::PasskeysConfig;
use crate::credential::{StoredPasskey, owner_from_key};
use crate::error::PasskeyError;
use crate::relying_party::RelyingParty;
use crate::user::PasskeyUser;

const AUTHENTICATION: &str = "passkeys.authentication";

#[derive(Deserialize)]
struct PasskeyLogin {
    credential: PublicKeyCredential,
    #[serde(default)]
    remember: bool,
}

/// Where the browser goes after a passkey login.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct LoginResponse {
    /// The URL to visit next.
    pub redirect: String,
    /// Whether the user still owes a two-factor code at `redirect`.
    pub two_factor: bool,
}

/// `POST /passkeys/login/options`: the options the browser passes to
/// `navigator.credentials.get` for a login with any of the user's passkeys.
///
/// # Errors
///
/// Fails when the options can't be built.
pub async fn login_options(session: Session) -> laravel::Result<Json<RequestChallengeResponse>> {
    let relying_party = laravel::resolve::<RelyingParty>().await?;

    let (options, state) = relying_party
        .0
        .start_discoverable_authentication()
        .map_err(|error| PasskeyError::Configuration(error.to_string()))?;
    ceremony::start(&session, AUTHENTICATION, &state).await?;

    Ok(Json(options))
}

/// `POST /passkeys/login`: verifies the browser's passkey and logs its owner in. The body is
/// `{ "credential": ..., "remember": false }`.
///
/// A passkey proves both possession of a device and the user's presence or biometrics, so this
/// login skips the two-factor challenge. Use [`login_with_two_factor`] to ask for it anyway.
///
/// # Errors
///
/// Fails with [`PasskeyError::Rejected`] when the passkey doesn't verify, with
/// [`PasskeyError::NoCeremony`] without [`login_options`] first, and with a `429` after too many
/// attempts.
pub async fn login<U: PasskeyUser>(
    auth: Auth<U>,
    session: Session,
    request: Request,
) -> laravel::Result<Json<LoginResponse>> {
    let (user, remember) = verify::<U>(&session, &request).await?;

    auth.login(&user).remember(remember).await?;

    Ok(Json(redirect(false)))
}

/// `POST /passkeys/login`, for apps that want a two-factor code after a passkey too: users with
/// two-factor authentication enabled get a pending challenge instead of a session.
///
/// # Errors
///
/// Fails as [`login`] does.
pub async fn login_with_two_factor<U: PasskeyUser + TwoFactorAuthenticatable>(
    auth: Auth<U>,
    session: Session,
    request: Request,
) -> laravel::Result<Json<LoginResponse>> {
    let (user, remember) = verify::<U>(&session, &request).await?;

    if two_factor::is_enabled(&user).await? {
        two_factor::challenge(&user).remember(remember).start(&session)?;
        return Ok(Json(redirect(true)));
    }

    auth.login(&user).remember(remember).await?;

    Ok(Json(redirect(false)))
}

async fn verify<U: PasskeyUser>(session: &Session, request: &Request) -> laravel::Result<(U, bool)> {
    let per_minute = laravel::config().section::<PasskeysConfig>().attempts_per_minute;
    rate_limit::attempt(
        &format!("passkeys:login:{}", request.ip()),
        Limit::per_minute(per_minute),
    )
    .await??;

    let body: PasskeyLogin = crate::body::read(request)?;
    let state: DiscoverableAuthentication = ceremony::finish(session, AUTHENTICATION).await?;
    let relying_party = laravel::resolve::<RelyingParty>().await?;

    let (user_handle, credential_id) = relying_party
        .0
        .identify_discoverable_authentication(&body.credential)
        .map_err(PasskeyError::rejected)?;
    let stored = StoredPasskey::find_credential(credential_id)
        .await?
        .filter(|stored| {
            stored.authenticatable_type == U::PASSKEY_TYPE && stored.user_handle == user_handle.to_string()
        })
        .ok_or(PasskeyError::Rejected(None))?;

    let result = relying_party
        .0
        .finish_discoverable_authentication_v2(&body.credential, state, &stored.credential.0)
        .map_err(PasskeyError::rejected)?;

    let owner = owner_from_key(&stored.authenticatable_id).ok_or(PasskeyError::Rejected(None))?;
    let user = U::find_for_passkey(owner).await?.ok_or(PasskeyError::Rejected(None))?;
    stored.record_use(result.counter()).await?;

    Ok((user, body.remember))
}

fn redirect(two_factor: bool) -> LoginResponse {
    let config = laravel::config();
    let passkeys = config.section::<PasskeysConfig>();
    let redirect = if two_factor {
        &passkeys.two_factor_redirect
    } else {
        &passkeys.redirect
    };

    LoginResponse {
        redirect: redirect.clone(),
        two_factor,
    }
}
