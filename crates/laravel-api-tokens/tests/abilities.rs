//! Ability checks on API tokens.

mod common;

use laravel::testing::prelude::*;
use laravel_api_tokens::{ApiTokenError, HasApiTokens};

use common::user;

#[laravel::test(app = common::create)]
async fn a_token_with_the_ability_passes(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("ci", ["servers:read"]).await?;

    app.get("/api/servers")
        .token(token.plain_text.as_str())
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_token_missing_the_ability_is_forbidden(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("ci", ["servers:write"]).await?;

    app.get("/api/servers")
        .token(token.plain_text.as_str())
        .await
        .assert_forbidden()
        .assert_error_where(|error: &ApiTokenError| {
            matches!(error, ApiTokenError::MissingAbility(ability) if ability == "servers:read")
        });

    Ok(())
}

#[laravel::test(app = common::create)]
async fn every_ability_is_needed_when_all_are_required(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let reader = user.create_token("reader", ["servers:read"]).await?;
    let deployer = user
        .create_token("deployer", ["servers:read", "servers:deploy"])
        .await?;

    app.post("/api/deploys")
        .token(reader.plain_text.as_str())
        .await
        .assert_forbidden()
        .assert_error_where(|error: &ApiTokenError| {
            matches!(error, ApiTokenError::MissingAbility(ability) if ability == "servers:deploy")
        });
    app.post("/api/deploys")
        .token(deployer.plain_text.as_str())
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_wildcard_ability_allows_everything(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("admin", ["*"]).await?;

    app.get("/api/servers")
        .token(token.plain_text.as_str())
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn any_one_of_several_abilities_is_enough(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let admin = user.create_token("admin", ["servers:admin"]).await?;
    let reader = user.create_token("reader", ["servers:read"]).await?;

    app.delete("/api/servers")
        .token(admin.plain_text.as_str())
        .await
        .assert_ok();
    app.delete("/api/servers")
        .token(reader.plain_text.as_str())
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn ability_checks_need_a_token_even_for_logged_in_users(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    app.get("/session-servers")
        .acting_as(&user)
        .header("accept", "application/json")
        .await
        .assert_unauthorized()
        .assert_error::<ApiTokenError>();

    Ok(())
}
