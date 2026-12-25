use laravel::db;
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
/// [`login_options`].
///
/// It serializes as the JSON form of WebAuthn's `CredentialRequestOptions`:
/// `{ "publicKey": { "challenge": ..., ... }, "mediation": "conditional" }`, with binary fields in
/// base64url.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct LoginOptions(RequestChallengeResponse);

/// A passkey's answer to a login, for [`verify_login`]: the JSON that `toJSON()` returns for the
/// `PublicKeyCredential` from `navigator.credentials.get`, with binary fields in base64url.
///
/// It deserializes from that JSON, and works as a field of a `#[laravel::input]` struct, so
/// `Valid<T>` and `Json<T>` read it from a request body. A credential that isn't that JSON fails
/// to deserialize.
#[derive(Debug, Clone, Serialize, Deserialize, db::Json)]
#[serde(transparent)]
pub struct LoginCredential(PublicKeyCredential);

/// The answer to a passkey login, `{ "two_factor": false }`, from which the browser picks where to
/// go next.
///
/// [`handlers::login`](crate::handlers::login) answers with it. A login handler of your own that
/// may start a two-factor challenge answers with [`two_factor_challenge`](Self::two_factor_challenge)
/// in that case, so the browser knows to show the challenge page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct LoginResponse {
    /// Whether the passkey verified but the user still owes a two-factor code, so nobody is
    /// logged in yet.
    pub two_factor: bool,
}

impl LoginResponse {
    /// The passkey's owner is logged in.
    pub const fn logged_in() -> Self {
        Self { two_factor: false }
    }

    /// The passkey verified, and the user must pass a two-factor challenge before they're logged
    /// in.
    pub const fn two_factor_challenge() -> Self {
        Self { two_factor: true }
    }
}

/// Starts a login with any of the user's passkeys: the options the browser passes to
/// `navigator.credentials.get`.
///
/// The ceremony waits five minutes for [`verify_login`], for this session. Asking again replaces
/// the session's earlier login. Each call counts against the client's
/// `PASSKEYS_LOGIN_OPTIONS_PER_MINUTE`, by `request.ip_network()`, before anything is stored.
///
/// # Errors
///
/// Fails with the framework's [`TooManyAttempts`](laravel::rate_limit::TooManyAttempts), a `429`,
/// once the client has used up its limit, and with [`PasskeyError::Configuration`] when the
/// options can't be built.
pub async fn login_options(session: &Session, request: &Request) -> laravel::Result<LoginOptions> {
    let per_minute = laravel::config().section::<PasskeysConfig>().login_options_per_minute;
    rate_limit::attempt(
        &format!("passkeys:login-options:{}", request.ip_network()),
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

/// Verifies a passkey's answer to the session's login, and returns its owner without logging them in.
///
/// Log them in with `auth.login`, start a two-factor challenge, or refuse them: what follows is the
/// application's choice.
///
/// Each call counts against the client's `PASSKEYS_ATTEMPTS_PER_MINUTE`, by `request.ip_network()`,
/// before anything is checked, and a verified passkey starts the count over. The passkey must
/// belong to a user of type `U` under the user handle the answer names, and its signature
/// counter must rise for authenticators that keep one.
///
/// # Errors
///
/// Fails with the framework's [`TooManyAttempts`](laravel::rate_limit::TooManyAttempts), a `429`,
/// once the client has used up its attempts. Any other answer uses the ceremony up, and fails with
/// [`PasskeyError::NoCeremony`] when the session has no login from [`login_options`], and with
/// [`PasskeyError::Rejected`] when the passkey doesn't verify or `find_for_passkey` returns no
/// owner.
pub async fn verify_login<U: PasskeyUser>(
    session: &Session,
    request: &Request,
    credential: &LoginCredential,
) -> laravel::Result<U> {
    let per_minute = laravel::config().section::<PasskeysConfig>().attempts_per_minute;
    let attempts = format!("passkeys:login:{}", request.ip_network());
    rate_limit::attempt(&attempts, Limit::per_minute(per_minute)).await??;

    let state: DiscoverableAuthentication = ceremony::finish(session, AUTHENTICATION).await?;
    let relying_party = laravel::resolve::<RelyingParty>().await?;

    let (user_handle, credential_id) = relying_party
        .0
        .identify_discoverable_authentication(&credential.0)
        .map_err(PasskeyError::rejected)?;
    let stored = StoredPasskey::find_credential(credential_id)
        .await?
        .filter(|stored| stored.belongs_to::<U>(user_handle))
        .ok_or(PasskeyError::Rejected(None))?;

    let result = relying_party
        .0
        .finish_discoverable_authentication_v2(&credential.0, state, &stored.credential.0)
        .map_err(PasskeyError::rejected)?;

    let owner = owner_from_key(&stored.authenticatable_id).ok_or(PasskeyError::Rejected(None))?;
    let user = U::find_for_passkey(owner).await?.ok_or(PasskeyError::Rejected(None))?;
    stored.record_use(result.counter()).await?;
    rate_limit::clear(&attempts).await?;

    Ok(user)
}
