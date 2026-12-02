use laravel::config::Config;
use totp_rs::{Algorithm, Builder, Secret, Totp};

use crate::config::TwoFactorConfig;
use crate::error::TwoFactorError;

const DIGITS: u8 = 6;
const STEP_SECONDS: u64 = 30;

pub(crate) fn generate_secret() -> String {
    Secret::generate().to_base32()
}

/// The authenticator that checks codes. The secret and the timing decide the codes, so it leaves
/// out the issuer and account name, which only the setup URL shows.
pub(crate) fn authenticator(secret: &str) -> laravel::Result<Totp> {
    builder(secret)?
        .build()
        .map_err(|error| TwoFactorError::Setup(error.to_string()).into())
}

/// The `otpauth://` URL that authenticator apps scan, naming the issuer and the user's account.
pub(crate) fn setup_url(secret: &str, account: String) -> laravel::Result<String> {
    if account.contains(':') {
        return Err(TwoFactorError::InvalidAccountName.into());
    }
    let issuer = issuer(&laravel::config()).to_owned();

    builder(secret)?
        .with_issuer(Some(issuer))
        .with_account_name(account)
        .build()
        .and_then(|authenticator| authenticator.to_url())
        .map_err(|error| TwoFactorError::Setup(error.to_string()).into())
}

/// The name authenticator apps show for the application: `TWO_FACTOR_ISSUER`, or else the app's
/// name.
pub(crate) fn issuer(config: &Config) -> &str {
    config
        .section::<TwoFactorConfig>()
        .issuer
        .as_deref()
        .unwrap_or(&config.app.name)
}

fn builder(secret: &str) -> laravel::Result<Builder> {
    let window = laravel::config().section::<TwoFactorConfig>().window;
    let secret = Secret::try_from_base32(secret).map_err(|error| TwoFactorError::Setup(error.to_string()))?;

    Ok(Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(DIGITS)
        .with_step_duration(STEP_SECONDS)
        .with_skew(window)
        .with_secret(secret))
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
