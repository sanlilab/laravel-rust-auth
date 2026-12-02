use laravel::cache;
use laravel::session::Session;
use serde::Serialize;
use serde::de::DeserializeOwned;
use webauthn_rs::DEFAULT_AUTHENTICATOR_TIMEOUT;

use crate::error::PasskeyError;

/// Keeps a ceremony's state in the cache under a random ID, and puts the ID in the session,
/// replacing the session's earlier ceremony of the same kind.
///
/// The session holds only the ID because a session in a cookie lives on in every copy of that
/// cookie, so a state kept there could be used again. A cache entry can be taken once, and a new
/// ID per ceremony keeps it that way: an ID never names a second state. Two requests that start
/// a ceremony for the same session at once, or with an old copy of a cookie session, can leave an
/// earlier entry behind until it expires.
pub(crate) async fn start<T: Serialize + Sync>(session: &Session, slot: &str, state: &T) -> laravel::Result<()> {
    if let Some(earlier) = session.get::<String>(slot) {
        cache::forget(&key(&earlier)).await?;
    }
    let id = laravel::str::random(40);
    cache::put(&key(&id), state, DEFAULT_AUTHENTICATOR_TIMEOUT).await?;
    session.put(slot, id);

    Ok(())
}

/// Takes the state of the session's ceremony out of the cache, so the ceremony works once.
///
/// Two requests that send the same session at once may both read the state, but forgetting a
/// key reports a removal to one caller only, and only that request goes on.
pub(crate) async fn finish<T: DeserializeOwned>(session: &Session, slot: &str) -> laravel::Result<T> {
    let id: String = session.pull(slot).ok_or(PasskeyError::NoCeremony)?;
    let key = key(&id);
    let state: Option<T> = cache::get(&key).await?;

    if !cache::forget(&key).await? {
        return Err(PasskeyError::NoCeremony.into());
    }

    state.ok_or_else(|| PasskeyError::NoCeremony.into())
}

fn key(id: &str) -> String {
    format!("passkeys:ceremony:{id}")
}
