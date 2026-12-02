use laravel::auth::Authenticated;
use laravel::http::{Created, Json, NoContent, Request};
use laravel::routing::Params;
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

#[derive(Deserialize)]
struct NewPasskey {
    #[serde(default)]
    name: Option<String>,
    credential: RegisterPublicKeyCredential,
}

/// `POST /passkeys/options`: the options the browser passes to `navigator.credentials.create`
/// to register a passkey for the logged-in user.
///
/// # Errors
///
/// Fails when the user's passkeys can't be loaded or the options can't be built.
pub async fn registration_options<U: PasskeyUser>(
    Authenticated(user): Authenticated<U>,
    session: Session,
) -> laravel::Result<Json<CreationChallengeResponse>> {
    let relying_party = laravel::resolve::<RelyingParty>().await?;
    let existing = StoredPasskey::of(&user).await?;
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
        owner: owner_key(&user)?,
        user_handle,
        state,
    };
    ceremony::start(&session, REGISTRATION, &pending).await?;

    Ok(Json(options))
}

/// `POST /passkeys`: verifies the browser's new credential and stores it for the logged-in
/// user. The body is `{ "name": "...", "credential": ... }`.
///
/// # Errors
///
/// Fails with [`PasskeyError::NoCeremony`] without [`registration_options`] for the same user
/// first, with
/// [`PasskeyError::Rejected`] when the credential doesn't verify, and with
/// [`PasskeyError::AlreadyRegistered`] when the credential is already stored.
pub async fn store<U: PasskeyUser>(
    Authenticated(user): Authenticated<U>,
    session: Session,
    request: Request,
) -> laravel::Result<Created<RegisteredPasskey>> {
    let body: NewPasskey = crate::body::read(&request)?;
    let name = passkey_name(body.name)?;
    let pending: PendingRegistration = ceremony::finish(&session, REGISTRATION).await?;
    if !pending.belongs_to(&user)? {
        return Err(PasskeyError::NoCeremony.into());
    }
    let relying_party = laravel::resolve::<RelyingParty>().await?;

    let passkey = relying_party
        .0
        .finish_passkey_registration(&body.credential, &pending.state)
        .map_err(PasskeyError::rejected)?;
    if StoredPasskey::find_credential(passkey.cred_id()).await?.is_some() {
        return Err(PasskeyError::AlreadyRegistered.into());
    }

    let stored = StoredPasskey::store(&user, pending.user_handle, name, passkey).await?;

    Ok(Created(stored.into()))
}

/// `GET /passkeys`: the logged-in user's passkeys.
///
/// # Errors
///
/// Fails when the passkeys can't be loaded.
pub async fn index<U: PasskeyUser>(
    Authenticated(user): Authenticated<U>,
) -> laravel::Result<Json<Vec<RegisteredPasskey>>> {
    Ok(Json(passkeys(&user).await?))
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
    delete(&user, id).await?;

    Ok(NoContent)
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
