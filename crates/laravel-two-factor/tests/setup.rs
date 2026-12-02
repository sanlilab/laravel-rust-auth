//! Enabling, confirming, and disabling two-factor authentication, and its recovery codes.

mod common;

use laravel::rate_limit::TooManyAttempts;
use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use laravel_two_factor::{self as two_factor, TwoFactorError};

use common::{current_code, user, user_with_two_factor};

#[laravel::test(app = common::create)]
async fn enabling_returns_a_qr_code_and_recovery_codes(_app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    let setup = two_factor::enable(&user).await?;

    assert!(setup.qr_code_svg().starts_with("<?xml") || setup.qr_code_svg().contains("<svg"));
    assert_eq!(setup.recovery_codes().len(), 8);
    assert_eq!(setup.setup_key().as_str().len(), 32);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn two_factor_is_off_until_the_first_code_is_confirmed(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = user("taylor@laravel.com").await?;
    let setup = two_factor::enable(&user).await?;

    assert!(!two_factor::is_enabled(&user).await?);

    two_factor::confirm(&user, &current_code(&setup)?).await?;

    assert!(two_factor::is_enabled(&user).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_wrong_confirmation_code_fails_validation(_app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let _setup = two_factor::enable(&user).await?;

    let error = two_factor::confirm(&user, "000000").await.unwrap_err();

    assert!(error.downcast_ref::<InvalidInput>().is_some());
    assert!(!two_factor::is_enabled(&user).await?);

    Ok(())
}

/// The database cache store, whose reads and writes await the database, so concurrent
/// confirmations interleave between counting an attempt and checking the code.
fn database_cache() -> Application {
    common::configure().with_env("CACHE_STORE", "database").create()
}

#[laravel::test(app = database_cache)]
async fn concurrent_wrong_confirmation_codes_cannot_outrun_the_throttle(_app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;
    let _setup = two_factor::enable(&user).await?;

    let attempts = (0..10).map(|_| two_factor::confirm(&user, "000000"));
    let outcomes = futures_util::future::join_all(attempts).await;

    let throttled = outcomes
        .iter()
        .filter(|outcome| outcome.as_ref().is_err_and(laravel::Error::is::<TooManyAttempts>))
        .count();
    assert_eq!(throttled, 5);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_account_name_with_a_colon_cannot_enable_two_factor(_app: Application) -> laravel::Result<()> {
    let user = user("taylor:admin@laravel.com").await?;

    let error = two_factor::enable(&user).await.unwrap_err();

    assert!(matches!(
        error.downcast_ref::<TwoFactorError>(),
        Some(TwoFactorError::InvalidAccountName)
    ));
    assert_two_factor_is_off(&user).await?;

    Ok(())
}

async fn assert_two_factor_is_off(user: &common::User) -> laravel::Result<()> {
    assert!(!two_factor::is_enabled(user).await?);
    assert_eq!(two_factor::remaining_recovery_codes(user).await?, 0);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn confirming_without_enabling_first_fails(_app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    let error = two_factor::confirm(&user, "123456").await.unwrap_err();

    assert!(matches!(
        error.downcast_ref::<TwoFactorError>(),
        Some(TwoFactorError::NotEnabled)
    ));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn enabling_again_after_confirming_fails(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, _) = user_with_two_factor("taylor@laravel.com").await?;

    let error = two_factor::enable(&user).await.unwrap_err();

    assert!(matches!(
        error.downcast_ref::<TwoFactorError>(),
        Some(TwoFactorError::AlreadyEnabled)
    ));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn enabling_again_while_confirming_never_loses_the_confirmation(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = user("taylor@laravel.com").await?;
    let setup = two_factor::enable(&user).await?;
    let code = current_code(&setup)?;

    let (confirmed, _) = futures_util::future::join(two_factor::confirm(&user, &code), two_factor::enable(&user)).await;

    assert_eq!(confirmed.is_ok(), two_factor::is_enabled(&user).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_secret_is_stored_encrypted(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    let setup = two_factor::enable(&user).await?;

    app.assert_database_count("two_factor_credentials", 1).await;
    app.assert_database_missing(
        "two_factor_credentials",
        json!({ "secret": setup.setup_key().as_str() }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn only_hashes_of_recovery_codes_are_stored(app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    let setup = two_factor::enable(&user).await?;

    for code in setup.recovery_codes() {
        app.assert_database_missing("two_factor_recovery_codes", json!({ "code": code.as_str() }))
            .await;
    }
    app.assert_database_count("two_factor_recovery_codes", 8).await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn disabling_removes_the_secret_and_recovery_codes(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, _) = user_with_two_factor("taylor@laravel.com").await?;

    two_factor::disable(&user).await?;

    assert!(!two_factor::is_enabled(&user).await?);
    app.assert_database_empty("two_factor_credentials").await;
    app.assert_database_empty("two_factor_recovery_codes").await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn regenerating_recovery_codes_replaces_the_old_ones(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, setup) = user_with_two_factor("taylor@laravel.com").await?;

    let codes = two_factor::regenerate_recovery_codes(&user).await?;

    assert_eq!(codes.len(), 8);
    assert!(
        codes
            .iter()
            .all(|code| setup.recovery_codes().iter().all(|old| old.as_str() != code.as_str()))
    );
    assert_eq!(two_factor::remaining_recovery_codes(&user).await?, 8);

    Ok(())
}

fn four_recovery_codes() -> Application {
    common::configure().with_env("TWO_FACTOR_RECOVERY_CODES", "4").create()
}

#[laravel::test(app = four_recovery_codes)]
async fn the_number_of_recovery_codes_is_configurable(_app: Application) -> laravel::Result<()> {
    let user = user("taylor@laravel.com").await?;

    let setup = two_factor::enable(&user).await?;

    assert_eq!(setup.recovery_codes().len(), 4);

    Ok(())
}
