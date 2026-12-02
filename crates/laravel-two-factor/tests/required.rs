//! The `Required` middleware.

mod common;

use laravel::testing::prelude::*;
use laravel_two_factor::TwoFactorError;

use common::{user, user_with_two_factor};

#[laravel::test(app = common::create)]
async fn users_without_two_factor_are_forbidden(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    app.get("/admin")
        .acting_as(&user)
        .await
        .assert_forbidden()
        .assert_error::<TwoFactorError>();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn users_with_two_factor_pass(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, _) = user_with_two_factor("taylor@laravel.com").await?;

    app.get("/admin").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn browsers_may_be_sent_to_the_setup_page(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    app.get("/billing")
        .acting_as(&user)
        .await
        .assert_redirect_to("/settings/security");

    Ok(())
}
