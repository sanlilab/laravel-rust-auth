use laravel::http::Request;
use serde::de::DeserializeOwned;

/// Reads the WebAuthn JSON the browser sent. Its shape comes from the WebAuthn spec rather than
/// a form, so it's parsed directly instead of as validated input.
pub(crate) fn read<T: DeserializeOwned>(request: &Request) -> laravel::Result<T> {
    let content = request.content().map_or(&[][..], AsRef::as_ref);

    serde_json::from_slice(content)
        .map_err(|error| laravel::abort_with(422, format!("the request body is invalid: {error}")))
}
