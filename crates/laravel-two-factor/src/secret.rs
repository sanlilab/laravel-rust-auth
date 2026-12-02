use std::fmt;

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// The secret in base32, for users who type it into their authenticator app instead of
/// scanning the QR code.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct SetupKey(String);

impl SetupKey {
    pub(crate) fn new(key: String) -> Self {
        Self(key)
    }

    /// The key, to show to the user setting up their app.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SetupKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SetupKey([redacted])")
    }
}

/// A single-use recovery code, which logs a user in when they've lost their authenticator.
///
/// Users see their codes once. Only their hashes are stored.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct RecoveryCode(String);

impl RecoveryCode {
    pub(crate) fn generate() -> Self {
        Self(format!("{}-{}", laravel::str::random(10), laravel::str::random(10)))
    }

    /// The code, to show to the user.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for RecoveryCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryCode([redacted])")
    }
}

/// The SHA-256 hash of a recovery code, as the database stores it.
pub(crate) fn hash(code: &str) -> String {
    hex::encode(Sha256::digest(code.trim().as_bytes()))
}

pub(crate) fn hashes_match(left: &str, right: &str) -> bool {
    left.as_bytes().ct_eq(right.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_hides_secrets() {
        assert_eq!(
            format!("{:?}", SetupKey::new("JBSWY3DP".to_owned())),
            "SetupKey([redacted])"
        );
        assert_eq!(
            format!("{:?}", RecoveryCode("abc-def".to_owned())),
            "RecoveryCode([redacted])"
        );
    }

    #[test]
    fn surrounding_whitespace_does_not_change_a_codes_hash() {
        assert_eq!(hash(" abc-def\n"), hash("abc-def"));
    }
}
