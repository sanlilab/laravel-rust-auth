use std::fmt;

use laravel::model::update;
use laravel::rate_limit::{self, Limit};
use laravel::validation::InvalidInput;
use zeroize::Zeroizing;

use crate::config::TwoFactorConfig;
use crate::credential::{Credential, owner_key};
use crate::error::TwoFactorError;
use crate::secret::{RecoveryCode, SetupKey};
use crate::user::TwoFactorAuthenticatable;
use crate::{qr, totp};

/// The form field an answer arrives in, with the message a wrong answer shows next to it.
#[derive(Clone, Copy)]
pub(crate) struct AnswerField {
    name: &'static str,
    invalid: &'static str,
}

impl AnswerField {
    pub(crate) const CODE: Self = Self {
        name: "code",
        invalid: "The provided two-factor authentication code was invalid.",
    };
    pub(crate) const RECOVERY_CODE: Self = Self {
        name: "recovery_code",
        invalid: "The provided two-factor recovery code was invalid.",
    };
}

/// What a user needs to finish turning on two-factor authentication, from [`enable`].
#[must_use = "the secret and the recovery codes can't be read again, so show them to the user"]
pub struct Setup {
    qr_code: Zeroizing<String>,
    key: SetupKey,
    recovery_codes: Vec<RecoveryCode>,
}

impl Setup {
    /// An SVG QR code that authenticator apps scan. It holds the secret, so show it only to
    /// the user.
    #[must_use]
    pub fn qr_code_svg(&self) -> &str {
        &self.qr_code
    }

    /// The secret in base32, for typing into an authenticator app by hand.
    #[must_use]
    pub fn setup_key(&self) -> &SetupKey {
        &self.key
    }

    /// The recovery codes. Show them once: only their hashes are stored.
    #[must_use]
    pub fn recovery_codes(&self) -> &[RecoveryCode] {
        &self.recovery_codes
    }
}

impl fmt::Debug for Setup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Setup")
            .field("qr_code", &"[redacted]")
            .field("key", &self.key)
            .field("recovery_codes", &self.recovery_codes.len())
            .finish()
    }
}

/// Starts turning on two-factor authentication for the user.
///
/// It stores a new encrypted secret and fresh recovery codes, and returns the QR code to
/// scan. Two-factor authentication isn't enabled until the user proves their app works with
/// [`confirm`]. Calling it again before confirming starts over with a new secret.
///
/// ```no_run
/// # use laravel_two_factor::TwoFactorAuthenticatable;
/// use laravel_two_factor as two_factor;
///
/// # async fn show<U: TwoFactorAuthenticatable>(user: &U) -> laravel::Result<()> {
/// let setup = two_factor::enable(user).await?;
///
/// let svg = setup.qr_code_svg();
/// let codes: Vec<&str> = setup.recovery_codes().iter().map(|code| code.as_str()).collect();
/// # let _ = (svg, codes);
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// Fails with [`TwoFactorError::AlreadyEnabled`] when the user has already confirmed
/// two-factor authentication, with [`TwoFactorError::InvalidAccountName`] when the user's account
/// name contains `:`, and when the database can't be written.
#[must_use = "the secret and the recovery codes can't be read again, so show them to the user"]
pub async fn enable<U: TwoFactorAuthenticatable>(user: &U) -> laravel::Result<Setup> {
    let key = SetupKey::new(totp::generate_secret());
    let url = Zeroizing::new(totp::setup_url(key.as_str(), user.two_factor_account())?);

    let recovery_codes = laravel::db::transaction(async |_| {
        let credential = Credential::start(user, key.as_str()).await?;
        credential.replace_recovery_codes(recovery_code_count()).await
    })
    .await?;

    Ok(Setup {
        qr_code: Zeroizing::new(qr::svg(&url)?),
        key,
        recovery_codes,
    })
}

/// Finishes turning on two-factor authentication with a code from the user's app.
///
/// ```no_run
/// # use laravel_two_factor::TwoFactorAuthenticatable;
/// use laravel_two_factor as two_factor;
///
/// # async fn confirm<U: TwoFactorAuthenticatable>(user: &U, code: &str) -> laravel::Result<()> {
/// two_factor::confirm(user, code).await?;
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// A wrong or reused code fails validation on the `code` field. Too many codes in a minute are
/// throttled with a `429`. Fails with [`TwoFactorError::NotEnabled`] when [`enable`] wasn't
/// called first or replaced the secret meanwhile, and with [`TwoFactorError::AlreadyEnabled`]
/// when it's already confirmed.
pub async fn confirm<U: TwoFactorAuthenticatable>(user: &U, code: &str) -> laravel::Result<()> {
    let Some(credential) = Credential::of(user).await? else {
        return Err(TwoFactorError::NotEnabled.into());
    };
    if credential.is_confirmed() {
        return Err(TwoFactorError::AlreadyEnabled.into());
    }

    let key = format!("two_factor:confirm:{}:{}", U::TWO_FACTOR_TYPE, owner_key(user)?);
    throttled(&key, AnswerField::CODE, async || check_code(&credential, code).await).await?;

    let still_unconfirmed =
        Credential::query().filter(Credential::id.eq(credential.id) & Credential::confirmed_at.is_null());
    if update!(still_unconfirmed {
        confirmed_at: laravel::now()
    })
    .await?
        == 0
    {
        return Err(TwoFactorError::NotEnabled.into());
    }

    Ok(())
}

/// Turns off two-factor authentication, deleting the user's secret and recovery codes.
///
/// Ask for the user's password first, such as with the `current_password` validation rule.
///
/// # Errors
///
/// Fails when the database can't be written.
pub async fn disable<U: TwoFactorAuthenticatable>(user: &U) -> laravel::Result<()> {
    if let Some(credential) = Credential::of(user).await? {
        credential.delete().await?;
    }

    Ok(())
}

/// Whether the user has confirmed two-factor authentication, so logins need a code.
///
/// # Errors
///
/// Fails when the database can't be queried.
pub async fn is_enabled<U: TwoFactorAuthenticatable>(user: &U) -> laravel::Result<bool> {
    Ok(Credential::of(user)
        .await?
        .is_some_and(|credential| credential.is_confirmed()))
}

/// Replaces the user's recovery codes with new ones, which the user sees once.
///
/// # Errors
///
/// Fails with [`TwoFactorError::NotEnabled`] when the user has no two-factor secret, and when
/// the database can't be written.
#[must_use = "the new recovery codes can't be read again, so show them to the user"]
pub async fn regenerate_recovery_codes<U: TwoFactorAuthenticatable>(user: &U) -> laravel::Result<Vec<RecoveryCode>> {
    let Some(credential) = Credential::of(user).await? else {
        return Err(TwoFactorError::NotEnabled.into());
    };

    credential.replace_recovery_codes(recovery_code_count()).await
}

/// How many of the user's recovery codes are still unused.
///
/// # Errors
///
/// Fails when the database can't be queried.
pub async fn remaining_recovery_codes<U: TwoFactorAuthenticatable>(user: &U) -> laravel::Result<usize> {
    let Some(credential) = Credential::of(user).await? else {
        return Ok(0);
    };

    Ok(credential.unused_recovery_codes().await?.len())
}

/// Accepts the code once, when it's the current one for the credential.
pub(crate) async fn check_code(credential: &Credential, code: &str) -> laravel::Result<bool> {
    let authenticator = totp::authenticator(&credential.secret)?;

    Ok(match totp::matching_step(&authenticator, code)? {
        Some(step) => credential.claim_step(step).await?,
        None => false,
    })
}

/// Runs a check under the rate limit. Each check takes an attempt before it runs, so concurrent
/// answers can't all pass the limit before any is counted. A passed check clears the attempts,
/// and a failed one fails validation on `field`.
pub(crate) async fn throttled(
    key: &str,
    field: AnswerField,
    check: impl AsyncFnOnce() -> laravel::Result<bool>,
) -> laravel::Result<()> {
    let per_minute = laravel::config().section::<TwoFactorConfig>().attempts_per_minute;
    rate_limit::attempt(key, Limit::per_minute(per_minute)).await??;

    if !check().await? {
        return Err(InvalidInput::new().with(field.name, field.invalid).into());
    }

    rate_limit::clear(key).await
}

fn recovery_code_count() -> usize {
    laravel::config().section::<TwoFactorConfig>().recovery_codes
}
