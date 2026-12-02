//! The `api-tokens:prune-expired` command.

mod common;

use laravel::testing::prelude::*;
use laravel_api_tokens::HasApiTokens;

use common::user;

#[laravel::test(app = common::create)]
async fn pruning_deletes_tokens_that_expired_more_than_the_given_hours_ago(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let long_expired = user.create_token("old laptop", ["*"]).expires_in(1.hours()).await?;
    app.travel(26.hours());
    let just_expired = user.create_token("phone", ["*"]).expires_in(1.hours()).await?;
    let lasting = user.create_token("ci", ["*"]).await?;
    app.travel(2.hours());

    app.command("api-tokens:prune-expired --hours=24")
        .await
        .assert_successful();

    app.assert_database_missing("personal_access_tokens", json!({ "id": long_expired.token.id }))
        .await;
    app.assert_database_has("personal_access_tokens", json!({ "id": just_expired.token.id }))
        .await;
    app.assert_database_has("personal_access_tokens", json!({ "id": lasting.token.id }))
        .await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn pruning_waits_a_day_by_default(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let token = user.create_token("phone", ["*"]).expires_in(1.hours()).await?;
    app.travel(24.hours());

    app.command("api-tokens:prune-expired").await.assert_successful();

    app.assert_database_has("personal_access_tokens", json!({ "id": token.token.id }))
        .await;

    Ok(())
}
