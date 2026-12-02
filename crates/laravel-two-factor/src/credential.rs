use laravel::crypt::Encrypted;
use laravel::model::{create, model, update};
use laravel::time::Timestamp;

use crate::error::TwoFactorError;
use crate::secret::{self, RecoveryCode};
use crate::user::TwoFactorAuthenticatable;

/// A user's authenticator secret, and whether they've confirmed it.
#[model(table = "two_factor_credentials")]
pub(crate) struct Credential {
    pub(crate) id: i64,
    pub(crate) authenticatable_type: String,
    pub(crate) authenticatable_id: String,
    #[serde(skip)]
    pub(crate) secret: Encrypted<String>,
    pub(crate) confirmed_at: Option<Timestamp>,
    pub(crate) last_used_step: Option<i64>,
    pub(crate) created_at: Timestamp,
    pub(crate) updated_at: Timestamp,
}

/// The hash of one recovery code.
#[model(table = "two_factor_recovery_codes")]
pub(crate) struct StoredRecoveryCode {
    pub(crate) id: i64,
    pub(crate) two_factor_credential_id: i64,
    pub(crate) code: String,
    pub(crate) used_at: Option<Timestamp>,
    pub(crate) created_at: Timestamp,
    pub(crate) updated_at: Timestamp,
}

impl Credential {
    pub(crate) async fn of<U: TwoFactorAuthenticatable>(user: &U) -> laravel::Result<Option<Self>> {
        let owner = owner_key(user)?;

        Self::query()
            .filter(Self::authenticatable_type.eq(U::TWO_FACTOR_TYPE) & Self::authenticatable_id.eq(owner))
            .first()
            .await
    }

    /// Replaces the user's unconfirmed secret, if any, with a new one. Fails with
    /// [`TwoFactorError::AlreadyEnabled`] when the user has a confirmed secret, which only
    /// `disable` removes. Run it in a transaction, so a confirmation that lands meanwhile is
    /// either seen here or finds its secret gone.
    pub(crate) async fn start<U: TwoFactorAuthenticatable>(user: &U, secret: String) -> laravel::Result<Self> {
        let owner = owner_key(user)?;
        let users_secret =
            || Self::authenticatable_type.eq(U::TWO_FACTOR_TYPE) & Self::authenticatable_id.eq(owner.clone());

        Self::query()
            .filter(users_secret() & Self::confirmed_at.is_null())
            .delete()
            .await?;
        if Self::query().filter(users_secret()).first().await?.is_some() {
            return Err(TwoFactorError::AlreadyEnabled.into());
        }

        create!(Self {
            authenticatable_type: U::TWO_FACTOR_TYPE,
            authenticatable_id: owner,
            secret,
        })
        .await
    }

    pub(crate) fn is_confirmed(&self) -> bool {
        self.confirmed_at.is_some()
    }

    /// Records that a code from `step` was used, unless a code from that step or a later one
    /// already was. Returns whether this call claimed the step, so each code works once.
    pub(crate) async fn claim_step(&self, step: i64) -> laravel::Result<bool> {
        let unclaimed = Self::query()
            .filter(Self::id.eq(self.id) & (Self::last_used_step.is_null() | Self::last_used_step.lt(step)));

        Ok(update!(unclaimed { last_used_step: step }).await? == 1)
    }

    /// Replaces the credential's recovery codes in one transaction, so an interrupted request
    /// never leaves the user without the codes they last saw.
    pub(crate) async fn replace_recovery_codes(&self, count: usize) -> laravel::Result<Vec<RecoveryCode>> {
        let codes: Vec<RecoveryCode> = (0..count).map(|_| RecoveryCode::generate()).collect();

        laravel::db::transaction(async |_| {
            StoredRecoveryCode::query()
                .filter(StoredRecoveryCode::two_factor_credential_id.eq(self.id))
                .delete()
                .await?;

            for code in &codes {
                create!(StoredRecoveryCode {
                    two_factor_credential_id: self.id,
                    code: secret::hash(code.as_str()),
                })
                .await?;
            }

            Ok(())
        })
        .await?;

        Ok(codes)
    }

    /// Marks the recovery code used and returns `true`, or returns `false` when it isn't one of
    /// the credential's unused codes.
    pub(crate) async fn use_recovery_code(&self, code: &str) -> laravel::Result<bool> {
        let hash = secret::hash(code);
        let unused = self.unused_recovery_codes().await?;
        let Some(found) = unused.iter().find(|stored| secret::hashes_match(&stored.code, &hash)) else {
            return Ok(false);
        };

        let still_unused = StoredRecoveryCode::query()
            .filter(StoredRecoveryCode::id.eq(found.id) & StoredRecoveryCode::used_at.is_null());

        Ok(update!(still_unused {
            used_at: laravel::now()
        })
        .await?
            == 1)
    }

    pub(crate) async fn unused_recovery_codes(&self) -> laravel::Result<Vec<StoredRecoveryCode>> {
        StoredRecoveryCode::query()
            .filter(StoredRecoveryCode::two_factor_credential_id.eq(self.id) & StoredRecoveryCode::used_at.is_null())
            .get()
            .await
    }
}

pub(crate) fn owner_key<U: TwoFactorAuthenticatable>(user: &U) -> laravel::Result<String> {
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
