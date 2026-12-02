use laravel::auth::Authenticatable;

/// A user who can register passkeys and log in with them.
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
/// use laravel_passkeys::PasskeyUser;
///
/// impl PasskeyUser for User {
///     const PASSKEY_TYPE: &'static str = "user";
///
///     fn passkey_username(&self) -> String {
///         self.email.clone()
///     }
///
///     async fn find_for_passkey(id: i64) -> laravel::Result<Option<Self>> {
///         Self::find(id).await
///     }
/// }
/// ```
pub trait PasskeyUser: Authenticatable {
    /// The name stored with each passkey to tell apart the user types that own passkeys, such as
    /// `"user"`. Give each type its own: a passkey logs in only users of the type it was
    /// registered for.
    const PASSKEY_TYPE: &'static str;

    /// The account name the browser and password manager show, such as an email address.
    fn passkey_username(&self) -> String;

    /// A friendlier name to show next to the account, such as the user's full name.
    fn passkey_display_name(&self) -> String {
        self.passkey_username()
    }

    /// The user with the key, or `None` when the user doesn't exist or may not log in.
    ///
    /// # Errors
    ///
    /// Fails when the user can't be looked up.
    fn find_for_passkey(id: Self::Id) -> impl Future<Output = laravel::Result<Option<Self>>> + Send;
}
