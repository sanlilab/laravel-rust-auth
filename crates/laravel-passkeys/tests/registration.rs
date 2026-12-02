//! Registering, listing, and deleting passkeys.

#[expect(
    dead_code,
    reason = "registration tests don't log in, so they leave the login helpers unused"
)]
mod common;

use laravel::testing::prelude::*;
use laravel_passkeys::{self as passkeys, PasskeyError};

use common::{Browser, user};

#[laravel::test(app = common::create)]
async fn a_user_registers_a_passkey(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    Browser::new()
        .register(&app, &user, "MacBook")
        .await?
        .assert_created()
        .assert_json(json!({ "name": "MacBook" }));

    let stored = passkeys::passkeys(&user).await?;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].name, "MacBook");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn registration_asks_for_a_passkey_that_can_log_in_without_a_username(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    app.post("/passkeys/options")
        .acting_as(&user)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({
            "publicKey": {
                "authenticatorSelection": { "residentKey": "required", "requireResidentKey": true },
            },
        }));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_corrupt_stored_user_handle_is_a_server_error(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    Browser::new().register(&app, &user, "MacBook").await?.assert_created();
    laravel::db::table("passkeys")
        .update(laravel::db::values! { user_handle: "not-a-uuid" })
        .await?;

    app.post("/passkeys/options")
        .acting_as(&user)
        .header("accept", "application/json")
        .await
        .assert_server_error();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn guests_cannot_register_passkeys(app: Application) {
    app.post("/passkeys/options")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
}

#[laravel::test(app = common::create)]
async fn registering_needs_options_first(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    let options = app.post("/passkeys/options").acting_as(&user).await;
    let credential = browser.create(&options.json())?;

    app.post("/passkeys")
        .acting_as(&user)
        .json(json!({ "name": "MacBook", "credential": credential }))
        .await
        .assert_unprocessable()
        .assert_error::<PasskeyError>();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_registration_ceremony_works_once(app: Application) -> laravel::Result<()> {
    registration_ceremony_works_once(&app).await
}

#[laravel::test(app = common::with_cookie_sessions)]
async fn a_registration_ceremony_works_once_even_when_the_cookie_is_sent_again(
    app: Application,
) -> laravel::Result<()> {
    registration_ceremony_works_once(&app).await
}

/// Deleting the passkey first keeps the duplicate check from stopping the second request, so
/// only the ceremony can.
async fn registration_ceremony_works_once(app: &Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let options = app.post("/passkeys/options").acting_as(&user).await;
    let credential = Browser::new().create(&options.json())?;
    let store = || {
        app.post("/passkeys")
            .acting_as(&user)
            .with_cookies_from(&options)
            .json(json!({ "name": "MacBook", "credential": credential }))
    };

    store().await.assert_created();
    laravel::db::table("passkeys").delete().await?;

    store()
        .await
        .assert_unprocessable()
        .assert_error_where(|error: &PasskeyError| matches!(error, PasskeyError::NoCeremony));
    app.assert_database_empty("passkeys").await;

    Ok(())
}

#[laravel::test(app = common::with_database_cache)]
async fn asking_for_registration_options_again_replaces_the_sessions_ceremony(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let first = app.post("/passkeys/options").acting_as(&user).await;
    first.assert_ok();
    let entries = common::cache_entries().await?;

    let again = app
        .post("/passkeys/options")
        .acting_as(&user)
        .with_cookies_from(&first)
        .await;

    again.assert_ok();
    assert_eq!(
        common::cache_entries().await?,
        entries,
        "the earlier ceremony left the cache"
    );
    let credential = Browser::new().create(&again.json())?;
    app.post("/passkeys")
        .acting_as(&user)
        .with_cookies_from(&again)
        .json(json!({ "name": "MacBook", "credential": credential }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_registration_started_for_another_user_is_rejected(app: Application) -> laravel::Result<()> {
    let taylor = user("taylor@laravel.com").await?;
    let abigail = user("abigail@laravel.com").await?;
    let options = app.post("/passkeys/options").acting_as(&taylor).await;
    let credential = Browser::new().create(&options.json())?;

    app.post("/passkeys")
        .acting_as(&abigail)
        .with_cookies_from(&options)
        .json(json!({ "name": "MacBook", "credential": credential }))
        .await
        .assert_unprocessable()
        .assert_error_where(|error: &PasskeyError| matches!(error, PasskeyError::NoCeremony));
    app.assert_database_empty("passkeys").await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_tampered_registration_is_rejected(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    let options = app.post("/passkeys/options").acting_as(&user).await;
    let mut credential = browser.create(&options.json())?;
    credential["response"]["clientDataJSON"] = json!("eyJ0eXBlIjoid2ViYXV0aG4uY3JlYXRlIn0");

    app.post("/passkeys")
        .acting_as(&user)
        .with_cookies_from(&options)
        .json(json!({ "name": "MacBook", "credential": credential }))
        .await
        .assert_unprocessable()
        .assert_error_where(|error: &PasskeyError| matches!(error, PasskeyError::Rejected(_)));
    app.assert_database_empty("passkeys").await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn passkey_names_are_limited(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    Browser::new()
        .register(&app, &user, &"a".repeat(256))
        .await?
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_user_lists_and_deletes_their_passkeys(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    Browser::new().register(&app, &user, "MacBook").await?.assert_created();
    Browser::new().register(&app, &user, "iPhone").await?.assert_created();
    let listed = passkeys::passkeys(&user).await?;

    app.get("/passkeys")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!([{ "name": "MacBook" }, { "name": "iPhone" }]));
    app.delete(format!("/passkeys/{}", listed[0].id))
        .acting_as(&user)
        .await
        .assert_no_content();

    assert_eq!(passkeys::passkeys(&user).await?.len(), 1);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_user_cannot_delete_someone_elses_passkey(app: Application) -> laravel::Result<()> {
    let taylor = user("taylor@laravel.com").await?;
    let abigail = user("abigail@laravel.com").await?;
    Browser::new()
        .register(&app, &taylor, "MacBook")
        .await?
        .assert_created();
    let passkey = &passkeys::passkeys(&taylor).await?[0];

    app.delete(format!("/passkeys/{}", passkey.id))
        .acting_as(&abigail)
        .await
        .assert_not_found();

    assert_eq!(passkeys::passkeys(&taylor).await?.len(), 1);

    Ok(())
}
