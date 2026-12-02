use totp_rs::{Algorithm, Secret, Totp};

use crate::config::TwoFactorConfig;
use crate::error::TwoFactorError;

const DIGITS: u8 = 6;
const STEP_SECONDS: u64 = 30;

pub(crate) fn generate_secret() -> String {
    Secret::generate().to_base32()
}

pub(crate) fn authenticator(secret: &str, account: String) -> laravel::Result<Totp> {
    let config = laravel::config();
    let section = config.section::<TwoFactorConfig>();
    let issuer = section.issuer.clone().unwrap_or_else(|| config.app.name.clone());
    let secret = Secret::try_from_base32(secret).map_err(|error| TwoFactorError::Setup(error.to_string()))?;

    totp_rs::Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(DIGITS)
        .with_step_duration(STEP_SECONDS)
        .with_skew(section.window)
        .with_secret(secret)
        .with_issuer(Some(issuer))
        .with_account_name(account)
        .build()
        .map_err(|error| TwoFactorError::Setup(error.to_string()).into())
}

/// The time step the code belongs to, or `None` when it isn't valid right now.
pub(crate) fn matching_step(authenticator: &Totp, code: &str) -> laravel::Result<Option<i64>> {
    let code: String = code.chars().filter(|character| !character.is_whitespace()).collect();
    let now = u64::try_from(laravel::now().timestamp().as_second())?;

    authenticator
        .check(&code, now)
        .map(i64::try_from)
        .transpose()
        .map_err(Into::into)
}
