use laravel::console::{Console, command};
use laravel::time::Span;

use crate::token::PersonalAccessToken;

/// Delete the API tokens that expired more than the given number of hours ago.
#[command("api-tokens:prune-expired")]
pub(crate) async fn prune_expired(
    /// Delete tokens that expired more than this many hours ago.
    #[arg(long, default_value_t = 24)]
    hours: u32,
    console: &mut Console,
) -> laravel::Result<()> {
    let cutoff = laravel::now().checked_sub(Span::new().try_hours(hours)?)?.timestamp();

    PersonalAccessToken::query()
        .filter(PersonalAccessToken::expires_at.lt(cutoff))
        .delete()
        .await?;

    console.info(format!(
        "Tokens expired for more than {hours} hours pruned successfully."
    ));

    Ok(())
}
