use laravel::http::Request;
use laravel::rate_limit::{self, Limit};
use laravel::session::Session;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{DiscoverableAuthentication, PublicKeyCredential, RequestChallengeResponse};

use crate::ceremony;
use crate::config::PasskeysConfig;
use crate::credential::{StoredPasskey, owner_from_key};
use crate::error::PasskeyError;
use crate::relying_party::RelyingParty;
use crate::user::PasskeyUser;

const AUTHENTICATION: &str = "passkeys.authentication";

/// The options the browser passes to `navigator.credentials.get` to log in with a passkey, from
/// [`handlers::login_options`](crate::handlers::login_options).
///
/// It serializes as the JSON form of WebAuthn's `CredentialRequestOptions`:
/// `{ "publicKey": { "challenge": ..., ... }, "mediation": "conditional" }`, with binary fields in
/// base64url.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct LoginOptions(RequestChallengeResponse);

/// Where the browser goes after a passkey login.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct LoginResponse {
    /// The URL to visit next.
    pub redirect: String,
    /// Whether the user still owes a two-factor code at `redirect`.
    pub two_factor: bool,
}

impl LoginResponse {
    /// Sends the browser to `PASSKEYS_REDIRECT`, or to `PASSKEYS_TWO_FACTOR_REDIRECT` when the
    /// user still owes a two-factor code.
    pub(crate) fn new(two_factor: bool) -> Self {
        let config = laravel::config();
        let passkeys = config.section::<PasskeysConfig>();
        let redirect = if two_factor {
            &passkeys.two_factor_redirect
        } else {
            &passkeys.redirect
        };

        Self {
            redirect: redirect.clone(),
            two_factor,
        }
    }
}

/// The body of `POST /passkeys/login`: `{ "credential": ..., "remember": false }`.
#[derive(Deserialize)]
struct PasskeyLogin {
    credential: PublicKeyCredential,
    #[serde(default)]
    remember: bool,
}

/// Starts a login with any of the user's passkeys, keeping the ceremony for the session.
pub(crate) async fn start(session: &Session, request: &Request) -> laravel::Result<LoginOptions> {
    let per_minute = laravel::config().section::<PasskeysConfig>().login_options_per_minute;
    rate_limit::attempt(
        &format!("passkeys:login-options:{}", request.ip()),
        Limit::per_minute(per_minute),
    )
    .await??;

    let relying_party = laravel::resolve::<RelyingParty>().await?;

    let (options, state) = relying_party
        .0
        .start_discoverable_authentication()
        .map_err(|error| PasskeyError::Configuration(error.into()))?;
    ceremony::start(session, AUTHENTICATION, &state).await?;

    Ok(LoginOptions(options))
}

/// Verifies the browser's passkey against the session's ceremony, returning its owner and
/// whether to remember them. A verified passkey starts the client's attempts over.
pub(crate) async fn verify<U: PasskeyUser>(session: &Session, request: &Request) -> laravel::Result<(U, bool)> {
    let per_minute = laravel::config().section::<PasskeysConfig>().attempts_per_minute;
    let attempts = format!("passkeys:login:{}", request.ip());
    rate_limit::attempt(&attempts, Limit::per_minute(per_minute)).await??;

    let body: PasskeyLogin = crate::body::read(request)?;
    let state: DiscoverableAuthentication = ceremony::finish(session, AUTHENTICATION).await?;
    let relying_party = laravel::resolve::<RelyingParty>().await?;

    let (user_handle, credential_id) = relying_party
        .0
        .identify_discoverable_authentication(&body.credential)
        .map_err(PasskeyError::rejected)?;
    let stored = StoredPasskey::find_credential(credential_id)
        .await?
        .filter(|stored| stored.belongs_to::<U>(user_handle))
        .ok_or(PasskeyError::Rejected(None))?;

    let result = relying_party
        .0
        .finish_discoverable_authentication_v2(&body.credential, state, &stored.credential.0)
        .map_err(PasskeyError::rejected)?;

    let owner = owner_from_key(&stored.authenticatable_id).ok_or(PasskeyError::Rejected(None))?;
    let user = U::find_for_passkey(owner).await?.ok_or(PasskeyError::Rejected(None))?;
    stored.record_use(result.counter()).await?;
    rate_limit::clear(&attempts).await?;

    Ok((user, body.remember))
}
