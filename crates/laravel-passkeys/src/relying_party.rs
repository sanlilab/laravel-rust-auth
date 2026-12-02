use webauthn_rs::prelude::Url;
use webauthn_rs::{Webauthn, WebauthnBuilder};

use crate::config::PasskeysConfig;
use crate::error::PasskeyError;

/// The server side of WebAuthn, built once from [`PasskeysConfig`].
pub(crate) struct RelyingParty(pub(crate) Webauthn);

impl RelyingParty {
    pub(crate) fn from_config(config: &laravel::config::Config) -> laravel::Result<Self> {
        let passkeys = config.section::<PasskeysConfig>();
        let origin = passkeys.origin.as_deref().unwrap_or(&config.app.url);
        let origin =
            Url::parse(origin).map_err(|error| PasskeyError::Configuration(format!("origin `{origin}`: {error}")))?;
        let id = match &passkeys.relying_party_id {
            Some(id) => id.clone(),
            None => origin
                .host_str()
                .ok_or_else(|| PasskeyError::Configuration(format!("origin `{origin}` has no host")))?
                .to_owned(),
        };
        let name = passkeys.relying_party_name.as_deref().unwrap_or(&config.app.name);

        let webauthn = WebauthnBuilder::new(&id, &origin)
            .and_then(|builder| builder.rp_name(name).build())
            .map_err(|error| PasskeyError::Configuration(error.to_string()))?;

        Ok(Self(webauthn))
    }
}
