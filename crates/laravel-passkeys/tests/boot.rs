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
async fn a_limit_of_zero_attempts_stops_the_application_from_booting() {
    let error = boot_error("PASSKEYS_ATTEMPTS_PER_MINUTE", "0")
        .await
        .expect("booting should fail");

    assert!(error.contains("PASSKEYS_ATTEMPTS_PER_MINUTE"), "{error}");
}

#[laravel::test]
async fn a_limit_of_zero_login_options_stops_the_application_from_booting() {
    let error = boot_error("PASSKEYS_LOGIN_OPTIONS_PER_MINUTE", "0")
        .await
        .expect("booting should fail");

    assert!(error.contains("PASSKEYS_LOGIN_OPTIONS_PER_MINUTE"), "{error}");
}

#[laravel::test]
async fn an_origin_that_isnt_a_url_stops_the_application_from_booting() {
    let error = boot_error("PASSKEYS_ORIGIN", "not a url")
        .await
        .expect("booting should fail");

    assert!(error.contains("the origin `not a url`"), "{error}");
    assert!(
        error.contains("relative URL without a base"),
        "the URL parser's reason is kept: {error}"
    );
}
