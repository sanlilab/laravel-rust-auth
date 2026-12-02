use laravel::db;
use laravel::model::{create, model, update};
use laravel::time::Timestamp;
use serde::Serialize;
use sha2::{Digest, Sha256};
use webauthn_rs::prelude::{Passkey, Uuid};

use crate::error::PasskeyError;
use crate::user::PasskeyUser;

/// A registered passkey, as the `passkeys` table stores it.
#[model(table = "passkeys")]
pub(crate) struct StoredPasskey {
    pub(crate) id: i64,
    pub(crate) authenticatable_type: String,
    pub(crate) authenticatable_id: String,
    pub(crate) user_handle: String,
    pub(crate) credential_id: String,
    pub(crate) name: String,
    #[serde(skip)]
    pub(crate) credential: db::Json<Passkey>,
    /// The highest signature counter a login has shown, or 0 for authenticators without one.
    #[default]
    pub(crate) sign_count: i64,
    pub(crate) last_used_at: Option<Timestamp>,
    pub(crate) created_at: Timestamp,
    pub(crate) updated_at: Timestamp,
}

/// One of a user's passkeys, as a settings page lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct RegisteredPasskey {
    /// The passkey's key, for deleting it.
    pub id: i64,
    /// The name the user gave it, such as the device it lives on.
    pub name: String,
    /// When the user registered it.
    pub created_at: Timestamp,
    /// When the user last logged in with it.
    pub last_used_at: Option<Timestamp>,
}

impl From<StoredPasskey> for RegisteredPasskey {
    fn from(stored: StoredPasskey) -> Self {
        Self {
            id: stored.id,
            name: stored.name,
            created_at: stored.created_at,
            last_used_at: stored.last_used_at,
        }
    }
}

impl StoredPasskey {
    pub(crate) async fn of<U: PasskeyUser>(user: &U) -> laravel::Result<Vec<Self>> {
        let owner = owner_key(user)?;

        Self::query()
            .filter(Self::authenticatable_type.eq(U::PASSKEY_TYPE) & Self::authenticatable_id.eq(owner))
            .order_by(Self::id.asc())
            .get()
            .await
    }

    /// Whether the passkey was registered for a user of type `U` under the user handle that the
    /// browser's answer names.
    pub(crate) fn belongs_to<U: PasskeyUser>(&self, user_handle: Uuid) -> bool {
        self.authenticatable_type == U::PASSKEY_TYPE && Uuid::try_parse(&self.user_handle) == Ok(user_handle)
    }

    pub(crate) async fn find_credential(credential_id: &[u8]) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::credential_id.eq(fingerprint(credential_id))).await
    }

    pub(crate) async fn store<U: PasskeyUser>(
        user: &U,
        user_handle: Uuid,
        name: String,
        passkey: Passkey,
    ) -> laravel::Result<Self> {
        create!(Self {
            authenticatable_type: U::PASSKEY_TYPE,
            authenticatable_id: owner_key(user)?,
            user_handle: user_handle.to_string(),
            credential_id: fingerprint(passkey.cred_id()),
            name,
            credential: db::Json(passkey),
        })
        .await
    }

    /// Records a login with the passkey, whose signature counter must rise above the highest one
    /// seen. An authenticator that keeps a counter raises it on every signature, so a lower or
    /// equal one comes from a copy of the authenticator, or from a login that lost a race with a
    /// later one. A counter of 0 means the authenticator keeps none, as synced passkeys do.
    pub(crate) async fn record_use(&self, counter: u32) -> laravel::Result<()> {
        let counter = i64::from(counter);
        let below = if counter == 0 {
            Self::sign_count.eq(0)
        } else {
            Self::sign_count.lt(counter)
        };
        let this = Self::query().filter(Self::id.eq(self.id) & below);

        let recorded = update!(this {
            sign_count: counter,
            last_used_at: laravel::now(),
        })
        .await?;
        if recorded == 0 {
            return Err(PasskeyError::Rejected(Some(
                "the signature counter didn't rise above the highest one seen".into(),
            ))
            .into());
        }

        Ok(())
    }
}

/// The SHA-256 of a credential ID, which fits a unique index on every database.
pub(crate) fn fingerprint(credential_id: &[u8]) -> String {
    hex::encode(Sha256::digest(credential_id))
}

pub(crate) fn owner_key<U: PasskeyUser>(user: &U) -> laravel::Result<String> {
    Ok(match serde_json::to_value(user.auth_id())? {
        serde_json::Value::String(text) => text,
        other => other.to_string(),
    })
}

pub(crate) fn owner_from_key<Id: serde::de::DeserializeOwned>(text: &str) -> Option<Id> {
    serde_json::from_str(text)
        .ok()
        .or_else(|| serde_json::from_value(serde_json::Value::String(text.to_owned())).ok())
}
