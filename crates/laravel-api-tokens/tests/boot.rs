//! Settings that stop the application from booting.

#[expect(
    dead_code,
    reason = "boot tests build the application, so they leave the request helpers unused"
)]
mod common;

/// Why the application doesn't boot with the setting, with the causes the boot error prints.
async fn boot_error(name: &str, value: &str) -> Option<String> {
    let booted = common::configure().with_env(name, value).create().boot().await;

    booted.err().map(|error| format!("{error:#}"))
}

#[laravel::test]
async fn an_expiry_too_far_away_stops_the_application_from_booting() {
    let error = boot_error("API_TOKENS_EXPIRATION", "99999999999")
        .await
        .expect("booting should fail");

    assert!(error.contains("API_TOKENS_EXPIRATION"), "{error}");
}

#[laravel::test]
async fn an_expiry_past_the_last_representable_date_stops_the_application_from_booting() {
    let error = boot_error("API_TOKENS_EXPIRATION", "10000000000")
        .await
        .expect("booting should fail");

    assert!(error.contains("API_TOKENS_EXPIRATION"), "{error}");
}
