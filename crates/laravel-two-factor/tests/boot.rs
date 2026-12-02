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
async fn an_issuer_with_a_colon_stops_the_application_from_booting() {
    let error = boot_error("TWO_FACTOR_ISSUER", "Acme: Staging")
        .await
        .expect("booting should fail");

    assert!(error.contains("TWO_FACTOR_ISSUER"), "{error}");
}

#[laravel::test]
async fn an_app_name_with_a_colon_needs_an_issuer_without_one() {
    let error = boot_error("APP_NAME", "Acme: Staging")
        .await
        .expect("booting should fail");

    assert!(error.contains("TWO_FACTOR_ISSUER"), "{error}");
}

#[laravel::test]
async fn a_limit_of_zero_attempts_stops_the_application_from_booting() {
    let error = boot_error("TWO_FACTOR_ATTEMPTS_PER_MINUTE", "0")
        .await
        .expect("booting should fail");

    assert!(error.contains("TWO_FACTOR_ATTEMPTS_PER_MINUTE"), "{error}");
}
