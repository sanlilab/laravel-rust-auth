//! Middleware an application adds to the passkey routes.

#[expect(
    dead_code,
    reason = "route tests don't run ceremonies, so they leave the browser helpers unused"
)]
mod common;

use laravel::http::middleware::Throttle;
use laravel::testing::prelude::*;
use laravel_passkeys::PasskeyRoutes;

use common::{User, user};

fn throttled() -> Application {
    common::base()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route
                    .passkeys::<User>()
                    .management_middleware(Throttle::per_minute(1).bucket("manage"))
                    .login_middleware(Throttle::per_minute(2).bucket("login"));
            });
        })
        .create()
}

#[laravel::test(app = throttled)]
async fn management_middleware_runs_on_the_routes_that_manage_passkeys(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    app.get("/passkeys").acting_as(&user).await.assert_ok();
    app.get("/passkeys").acting_as(&user).await.assert_too_many_requests();
    app.post("/passkeys/login/options")
        .header("accept", "application/json")
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = throttled)]
async fn login_middleware_runs_only_on_the_login_routes(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    for _ in 0..2 {
        app.post("/passkeys/login/options")
            .header("accept", "application/json")
            .await
            .assert_ok();
    }
    app.post("/passkeys/login/options")
        .header("accept", "application/json")
        .await
        .assert_too_many_requests();
    app.get("/passkeys").acting_as(&user).await.assert_ok();

    Ok(())
}
