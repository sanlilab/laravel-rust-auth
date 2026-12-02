use laravel::auth::Authenticatable;

/// A user who can turn on two-factor authentication.
///
/// ```no_run
/// # use laravel::auth::{Authenticatable, RememberToken};
/// # use laravel::hash::PasswordHash;
/// # use laravel::model::model;
/// # #[model]
/// # #[derive(Authenticatable)]
/// # pub struct User {
/// #     pub id: i64,
/// #     pub email: String,
/// #     #[serde(skip)]
/// #     pub password: PasswordHash,
/// #     #[serde(skip)]
/// #     pub remember_token: Option<RememberToken>,
/// # }
/// use laravel_two_factor::TwoFactorAuthenticatable;
///
/// impl TwoFactorAuthenticatable for User {
///     const TWO_FACTOR_TYPE: &'static str = "user";
///
///     fn two_factor_account(&self) -> String {
///         self.email.clone()
///     }
///
///     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> {
///         Self::find(id).await
///     }
/// }
/// ```
pub trait TwoFactorAuthenticatable: Authenticatable {
    /// The name stored with each credential to tell apart the user types that use two-factor
    /// authentication, such as `"user"`. Give each type its own, or users of two types with the
    /// same key share one secret.
    const TWO_FACTOR_TYPE: &'static str;

    /// The account name authenticator apps show, such as the user's email address. It can't
    /// contain `:`, which the `otpauth://` URL uses to separate it from the issuer.
    fn two_factor_account(&self) -> String;

    /// The user with the key, or `None` when the user doesn't exist or may not log in.
    ///
    /// The challenge route calls it to load the user whose login is waiting for a code.
    ///
    /// # Errors
    ///
    /// Fails when the user can't be looked up.
    fn find_for_two_factor(id: Self::Id) -> impl Future<Output = laravel::Result<Option<Self>>> + Send;
}
