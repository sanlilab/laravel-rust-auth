use std::fmt;

use sha2::{Digest, Sha256};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// A token in plain text, which the user sees once when it's created.
///
/// It's wiped from memory when dropped, and its `Debug` output is redacted.
///
/// ```no_run
/// # use laravel_api_tokens::HasApiTokens;
/// # async fn issue<U: HasApiTokens>(user: &U) -> laravel::Result<laravel::http::Json<serde_json::Value>> {
/// let token = user.create_token("cli", ["*"]).await?;
///
/// Ok(laravel::http::Json(serde_json::json!({ "token": token.plain_text.as_str() })))
/// # }
/// ```
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct PlainTextToken(String);

impl PlainTextToken {
    pub(crate) fn new(text: String) -> Self {
        Self(text)
    }

    /// The token, to hand to the user who created it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PlainTextToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PlainTextToken([redacted])")
    }
}

/// A token as the client sends it: `{prefix}{id}|{secret}`.
pub(crate) struct Presented<'a> {
    pub(crate) id: i64,
    pub(crate) secret: &'a str,
}

impl<'a> Presented<'a> {
    pub(crate) fn parse(token: &'a str, prefix: &str) -> Option<Self> {
        let token = token.strip_prefix(prefix).unwrap_or(token);
        let (id, secret) = token.split_once('|')?;

        Some(Self {
            id: id.parse().ok()?,
            secret,
        })
    }
}

/// The SHA-256 hash of a token's secret, as the `token` column stores it.
pub(crate) fn hash(secret: &str) -> String {
    hex::encode(Sha256::digest(secret.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_parse_with_and_without_their_prefix() {
        let token = Presented::parse("acme_12|secret", "acme_").unwrap();

        assert_eq!((token.id, token.secret), (12, "secret"));
        assert_eq!(Presented::parse("12|secret", "acme_").unwrap().id, 12);
    }

    #[test]
    fn malformed_tokens_are_rejected() {
        assert!(Presented::parse("secret", "").is_none());
        assert!(Presented::parse("abc|secret", "").is_none());
    }

    #[test]
    fn debug_output_hides_the_token() {
        assert_eq!(
            format!("{:?}", PlainTextToken::new("1|s".to_owned())),
            "PlainTextToken([redacted])"
        );
    }
}
