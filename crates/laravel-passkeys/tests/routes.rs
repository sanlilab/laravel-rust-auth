//! The crate's handlers at paths the application chooses, and what they do without the
//! middleware an application should give them.

#[expect(
    dead_code,
    reason = "these tests build their own applications, so the default one stays unused"
)]
mod common;

use laravel::testing::prelude::*;
use laravel_passkeys::{self as passkeys, handlers};

use common::{Browser, PATHS, Paths, User, user};

const GIRIS: Paths = Paths {
    registration_options: "/hesap/passkey/secenekler",
    passkeys: "/hesap/passkey",
    passkey: "/hesap/passkey/{passkey}",
    login_options: "/giris/passkey/secenekler",
    login: "/giris/passkey",
};

fn at_the_applications_paths() -> Application {
    common::base()
        .with_routing(|routing, _| {
            routing.web(|route| common::passkey_routes(route, GIRIS));
        })
        .create()
}

/// The handlers that manage passkeys, registered without `Authenticate`.
fn without_authenticate() -> Application {
    common::base()
        .with_env("CACHE_STORE", "database")
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post(PATHS.registration_options, handlers::options::<User>);
                route.post(PATHS.passkeys, handlers::store::<User>);
                route.get(PATHS.passkeys, handlers::index::<User>);
                route.delete(PATHS.passkey, handlers::destroy::<User>);
            });
        })
        .create()
}

#[laravel::test(app = at_the_applications_paths)]
async fn the_handlers_serve_the_paths_the_application_chooses(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::at(GIRIS);

    browser.register(&app, &user, "MacBook").await?.assert_created();
    app.get(GIRIS.passkeys)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!([{ "name": "MacBook" }]));
    let response = browser.log_in(&app).await?;
    response.assert_ok().assert_authenticated_as(&user);
    assert_eq!(response.json(), json!({ "two_factor": false }));

    let passkey = &passkeys::passkeys(&user).await?[0];
    app.delete(format!("/hesap/passkey/{}", passkey.id))
        .acting_as(&user)
        .await
        .assert_no_content();
    app.assert_database_empty("passkeys").await;

    Ok(())
}

#[laravel::test(app = at_the_applications_paths)]
async fn nothing_is_served_where_the_application_registered_nothing(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    app.post("/passkeys/options").acting_as(&user).await.assert_not_found();
    app.post("/passkeys/login/options").await.assert_not_found();

    Ok(())
}

#[laravel::test(app = without_authenticate)]
async fn handlers_that_manage_passkeys_refuse_guests_without_authenticate(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let mut browser = Browser::new();
    browser.register(&app, &user, "MacBook").await?.assert_created();
    let passkey = &passkeys::passkeys(&user).await?[0];
    let options = app.post(PATHS.registration_options).acting_as(&user).await;
    let credential = Browser::new().create(&options.json())?;
    let entries = common::cache_entries().await?;

    app.post(PATHS.registration_options)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.post(PATHS.passkeys)
        .with_cookies_from(&options)
        .json(json!({ "name": "Stolen", "credential": credential }))
        .await
        .assert_unauthorized();
    app.get(PATHS.passkeys)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.delete(format!("/passkeys/{}", passkey.id))
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    assert_eq!(common::cache_entries().await?, entries, "a guest started no ceremony");
    let stored = passkeys::passkeys(&user).await?;
    assert_eq!(stored.len(), 1, "a guest stored and deleted nothing");
    assert_eq!(stored[0].name, "MacBook");

    Ok(())
}
