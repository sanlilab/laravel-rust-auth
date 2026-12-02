use laravel::auth::Authenticate;
use laravel::routing::Router;
use laravel_two_factor::TwoFactorAuthenticatable;

use crate::login::{login, login_options, login_with_two_factor};
use crate::registration::{destroy, index, registration_options, store};
use crate::user::PasskeyUser;

/// Adds the passkey routes to a router. Register them with your `web` routes, since passkey
/// ceremonies keep their state in the session.
///
/// | Route | Who | Does |
/// | --- | --- | --- |
/// | `POST /passkeys/options` | logged in | Starts registering a passkey |
/// | `POST /passkeys` | logged in | Stores the new passkey |
/// | `GET /passkeys` | logged in | Lists the user's passkeys |
/// | `DELETE /passkeys/{passkey}` | logged in | Deletes one of them |
/// | `POST /passkeys/login/options` | anyone | Starts a passkey login |
/// | `POST /passkeys/login` | anyone | Logs the passkey's owner in |
///
/// ```no_run
/// # mod app {
/// # use laravel::auth::{Authenticatable, RememberToken};
/// # use laravel::hash::PasswordHash;
/// # use laravel::model::model;
/// # #[model]
/// # #[derive(Authenticatable)]
/// # pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
/// # impl laravel_passkeys::PasskeyUser for User {
/// #     const PASSKEY_TYPE: &'static str = "user";
/// #     fn passkey_username(&self) -> String { self.email.clone() }
/// #     async fn find_for_passkey(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
/// # }
/// # }
/// # use app::User;
/// use laravel::prelude::*;
/// use laravel_passkeys::PasskeyRoutes;
///
/// pub fn routes(route: &mut Router) {
///     route.passkeys::<User>();
/// }
/// ```
pub trait PasskeyRoutes {
    /// Registers the passkey routes. A passkey login skips the two-factor challenge.
    fn passkeys<U: PasskeyUser>(&mut self) -> &mut Self;

    /// Registers the passkey routes, but a passkey login of a user with two-factor
    /// authentication enabled waits for their code, as with a password.
    fn passkeys_with_two_factor<U: PasskeyUser + TwoFactorAuthenticatable>(&mut self) -> &mut Self;
}

impl PasskeyRoutes for Router {
    fn passkeys<U: PasskeyUser>(&mut self) -> &mut Self {
        management::<U>(self);
        self.post("/passkeys/login", login::<U>);
        self
    }

    fn passkeys_with_two_factor<U: PasskeyUser + TwoFactorAuthenticatable>(&mut self) -> &mut Self {
        management::<U>(self);
        self.post("/passkeys/login", login_with_two_factor::<U>);
        self
    }
}

fn management<U: PasskeyUser>(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.post("/passkeys/options", registration_options::<U>);
        route.post("/passkeys", store::<U>);
        route.get("/passkeys", index::<U>);
        route.delete("/passkeys/{passkey}", destroy::<U>);
    });
    route.post("/passkeys/login/options", login_options);
}
