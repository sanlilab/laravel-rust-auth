use laravel::session::Session;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{CreationChallengeResponse, PasskeyRegistration, RegisterPublicKeyCredential, Uuid};
use webauthn_rs_proto::ResidentKeyRequirement;

use crate::ceremony;
use crate::credential::{RegisteredPasskey, StoredPasskey, owner_key};
use crate::error::PasskeyError;
use crate::relying_party::RelyingParty;
use crate::user::PasskeyUser;

const REGISTRATION: &str = "passkeys.registration";
const NAME_LIMIT: usize = 255;

/// The options the browser passes to `navigator.credentials.create` to register a passkey, from
/// [`handlers::options`](crate::handlers::options).
///
/// It serializes as the JSON form of WebAuthn's `CredentialCreationOptions`:
/// `{ "publicKey": { "challenge": ..., "user": ..., ... } }`, with binary fields in base64url.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct RegistrationOptions(CreationChallengeResponse);

/// A registration waiting for the browser's answer, for the user who asked for its options.
#[derive(Serialize, Deserialize)]
struct PendingRegistration {
    owner_type: String,
    owner: String,
    user_handle: Uuid,
    state: PasskeyRegistration,
}

impl PendingRegistration {
    fn belongs_to<U: PasskeyUser>(&self, user: &U) -> laravel::Result<bool> {
        Ok(self.owner_type == U::PASSKEY_TYPE && self.owner == owner_key(user)?)
    }
}

/// The body of `POST /passkeys`: `{ "name": "...", "credential": ... }`.
#[derive(Deserialize)]
pub(crate) struct NewPasskey {
    #[serde(default)]
    name: Option<String>,
    credential: RegisterPublicKeyCredential,
}

/// Starts registering a passkey for the user, keeping the ceremony for the session.
pub(crate) async fn start<U: PasskeyUser>(user: &U, session: &Session) -> laravel::Result<RegistrationOptions> {
    let relying_party = laravel::resolve::<RelyingParty>().await?;
    let existing = StoredPasskey::of(user).await?;
    let user_handle = match existing.first() {
        Some(passkey) => Uuid::parse_str(&passkey.user_handle).map_err(PasskeyError::rejected)?,
        None => Uuid::new_v4(),
    };
    let exclude = existing
        .iter()
        .map(|passkey| passkey.credential.0.cred_id().clone())
        .collect();

    let (mut options, state) = relying_party
        .0
        .start_passkey_registration(
            user_handle,
            &user.passkey_username(),
            &user.passkey_display_name(),
            Some(exclude),
        )
        .map_err(|error| PasskeyError::Configuration(error.to_string()))?;
    // Logging in asks for no username, so a passkey the authenticator doesn't keep as a
    // discoverable credential could never log in. `webauthn-rs` discourages them by default.
    let selection = options.public_key.authenticator_selection.get_or_insert_default();
    selection.resident_key = Some(ResidentKeyRequirement::Required);
    selection.require_resident_key = true;

    let pending = PendingRegistration {
        owner_type: U::PASSKEY_TYPE.to_owned(),
        owner: owner_key(user)?,
        user_handle,
        state,
    };
    ceremony::start(session, REGISTRATION, &pending).await?;

    Ok(RegistrationOptions(options))
}

/// Verifies the browser's new credential against the session's ceremony and stores it.
pub(crate) async fn finish<U: PasskeyUser>(
    user: &U,
    session: &Session,
    new: NewPasskey,
) -> laravel::Result<RegisteredPasskey> {
    let name = passkey_name(new.name)?;
    let pending: PendingRegistration = ceremony::finish(session, REGISTRATION).await?;
    if !pending.belongs_to(user)? {
        return Err(PasskeyError::NoCeremony.into());
    }
    let relying_party = laravel::resolve::<RelyingParty>().await?;

    let passkey = relying_party
        .0
        .finish_passkey_registration(&new.credential, &pending.state)
        .map_err(PasskeyError::rejected)?;
    if StoredPasskey::find_credential(passkey.cred_id()).await?.is_some() {
        return Err(PasskeyError::AlreadyRegistered.into());
    }

    Ok(StoredPasskey::store(user, pending.user_handle, name, passkey)
        .await?
        .into())
}

/// The user's passkeys, oldest first.
///
/// # Errors
///
/// Fails when the database can't be queried.
pub async fn passkeys<U: PasskeyUser>(user: &U) -> laravel::Result<Vec<RegisteredPasskey>> {
    Ok(StoredPasskey::of(user).await?.into_iter().map(Into::into).collect())
}

/// Deletes one of the user's passkeys, so it can't log in anymore.
///
/// # Errors
///
/// Fails with a `404` when the user has no passkey with the key.
pub async fn delete<U: PasskeyUser>(user: &U, id: i64) -> laravel::Result<()> {
    let passkey = StoredPasskey::of(user)
        .await?
        .into_iter()
        .find(|passkey| passkey.id == id)
        .ok_or_else(|| laravel::abort(404))?;

    passkey.delete().await
}

fn passkey_name(name: Option<String>) -> laravel::Result<String> {
    let name = name.map(|name| name.trim().to_owned()).filter(|name| !name.is_empty());
    let name = name.unwrap_or_else(|| "Passkey".to_owned());
    if name.chars().count() > NAME_LIMIT {
        return Err(InvalidInput::new()
            .with(
                "name",
                format!("The name field must not be greater than {NAME_LIMIT} characters."),
            )
            .into());
    }

    Ok(name)
}
