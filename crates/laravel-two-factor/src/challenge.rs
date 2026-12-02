use laravel::auth::Auth;
use laravel::http::{NoContent, Redirect, Response};
use laravel::routing::{Route, Router};
use laravel::session::Session;
use laravel::validation::ValidRequest;
use serde::{Deserialize, Serialize};

use crate::config::TwoFactorConfig;
use crate::credential::{Credential, owner_from_key, owner_key};
use crate::error::TwoFactorError;
use crate::setup::{AnswerField, check_code, throttled};
use crate::user::TwoFactorAuthenticatable;

const PENDING: &str = "two_factor.login";

#[derive(Serialize, Deserialize)]
struct PendingLogin {
    id: String,
    remember: bool,
}

/// A login waiting for its second factor, from [`challenge`].
#[derive(Debug)]
#[must_use = "the challenge only starts once `start` is called"]
pub struct Challenge {
    id: laravel::Result<String>,
    remember: bool,
}

/// Starts the second step of a login, for a user whose password was correct.
///
/// Call it in your login handler instead of logging the user in, then send them to your
/// challenge page. The user is logged in once they pass the challenge, such as through the
/// route [`TwoFactorRoutes::two_factor_challenge`] adds.
///
/// ```no_run
/// # use laravel::prelude::*;
/// # use laravel::auth::Auth;
/// # use laravel_two_factor::TwoFactorAuthenticatable;
/// use laravel_two_factor as two_factor;
///
/// # async fn login<U: TwoFactorAuthenticatable>(auth: Auth<U>, session: Session, email: &str, password: &laravel::hash::Password) -> laravel::Result<Redirect> {
/// let Some(user) = auth.validate(email, password).await? else {
///     laravel::validation::invalid!(email => "These credentials do not match our records.");
/// };
///
/// if two_factor::is_enabled(&user).await? {
///     two_factor::challenge(&user).remember(true).start(&session)?;
///
///     return Ok(Redirect::to("/two-factor-challenge"));
/// }
///
/// auth.login(&user).await?;
/// # Ok(Redirect::to("/"))
/// # }
/// ```
pub fn challenge<U: TwoFactorAuthenticatable>(user: &U) -> Challenge {
    Challenge {
        id: owner_key(user),
        remember: false,
    }
}

impl Challenge {
    /// Remembers the user with a cookie once they pass the challenge.
    pub fn remember(mut self, remember: bool) -> Self {
        self.remember = remember;
        self
    }

    /// Stores the pending login in the session, under a new session ID so that a session ID
    /// planted before the password was checked can't answer the challenge.
    ///
    /// # Errors
    ///
    /// Fails when the user's key can't be stored or the session ID can't be regenerated.
    pub fn start(self, session: &Session) -> laravel::Result<()> {
        let id = self.id?;
        session.regenerate()?;
        session.put(
            PENDING,
            PendingLogin {
                id,
                remember: self.remember,
            },
        );

        Ok(())
    }
}

/// Whether the session has a login waiting for its second factor, such as to decide whether
/// to show the challenge page.
#[must_use]
pub fn has_pending_challenge(session: &Session) -> bool {
    session.has(PENDING)
}

/// The answer to a two-factor challenge: a code from the user's app, or a recovery code.
#[laravel::input]
#[validate(anyone)]
pub struct ChallengeAnswer {
    /// The six-digit code from the authenticator app.
    pub code: Option<String>,
    /// One of the user's recovery codes.
    pub recovery_code: Option<String>,
}

impl std::fmt::Debug for ChallengeAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChallengeAnswer")
            .field("code", &self.code.as_ref().map(|_| "[redacted]"))
            .field("recovery_code", &self.recovery_code.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

/// Checks the answer to the session's pending challenge and logs the user in.
///
/// Use it in a challenge handler of your own, such as one that redirects to the intended page.
///
/// ```no_run
/// # use laravel::prelude::*;
/// # use laravel::auth::Auth;
/// # use laravel_two_factor::{ChallengeAnswer, TwoFactorAuthenticatable};
/// use laravel_two_factor as two_factor;
///
/// # async fn home() -> &'static str { "" }
/// # async fn store<U: TwoFactorAuthenticatable>(auth: Auth<U>, session: Session, Valid(answer): Valid<ChallengeAnswer>) -> laravel::Result<Redirect> {
/// two_factor::pass_challenge(&auth, &session, &answer).await?;
///
/// Ok(Redirect::intended(home, ()))
/// # }
/// ```
///
/// # Errors
///
/// Fails with [`TwoFactorError::NoPendingLogin`] when there's no pending login. A wrong or
/// reused code fails validation on the `code` or `recovery_code` field, and too many answers in
/// a minute are throttled with a `429`.
pub async fn pass_challenge<U: TwoFactorAuthenticatable>(
    auth: &Auth<U>,
    session: &Session,
    answer: &ChallengeAnswer,
) -> laravel::Result<U> {
    let pending: PendingLogin = session.get(PENDING).ok_or(TwoFactorError::NoPendingLogin)?;
    let user = find_user::<U>(&pending.id).await?;
    let credential = Credential::of(&user)
        .await?
        .filter(Credential::is_confirmed)
        .ok_or(TwoFactorError::NotEnabled)?;

    let key = format!("two_factor:challenge:{}:{}", U::TWO_FACTOR_TYPE, pending.id);
    match (&answer.recovery_code, &answer.code) {
        (Some(recovery_code), _) => {
            throttled(&key, AnswerField::RECOVERY_CODE, async || {
                credential.use_recovery_code(recovery_code).await
            })
            .await?;
        }
        (None, code) => {
            let code = code.as_deref().unwrap_or_default();
            throttled(&key, AnswerField::CODE, async || check_code(&credential, code).await).await?;
        }
    }

    session.forget(PENDING);
    auth.login(&user).remember(pending.remember).await?;

    Ok(user)
}

async fn find_user<U: TwoFactorAuthenticatable>(id: &str) -> laravel::Result<U> {
    let id = owner_from_key(id).ok_or(TwoFactorError::NoPendingLogin)?;

    U::find_for_two_factor(id)
        .await?
        .ok_or_else(|| TwoFactorError::NoPendingLogin.into())
}

/// `POST /two-factor-challenge`: passes the challenge and redirects to `TWO_FACTOR_REDIRECT`,
/// or answers `204 No Content` to JSON requests.
///
/// # Errors
///
/// Fails as [`pass_challenge`] does.
pub async fn store_challenge<U: TwoFactorAuthenticatable>(
    auth: Auth<U>,
    session: Session,
    answer: ValidRequest<ChallengeAnswer>,
) -> laravel::Result<Response> {
    pass_challenge(&auth, &session, &answer).await?;

    if answer.request().expects_json() {
        return Ok(Response::new(NoContent));
    }
    let redirect = laravel::config().section::<TwoFactorConfig>().redirect.clone();

    Ok(Response::new(Redirect::to(redirect)))
}

/// Adds the two-factor challenge route to a router.
pub trait TwoFactorRoutes {
    /// Registers `POST /two-factor-challenge`, which [`store_challenge`] handles. Register it
    /// with your `web` routes, for guests:
    ///
    /// ```no_run
    /// # mod app {
    /// # use laravel::auth::{Authenticatable, RememberToken};
    /// # use laravel::hash::PasswordHash;
    /// # use laravel::model::model;
    /// # #[model]
    /// # #[derive(Authenticatable)]
    /// # pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
    /// # impl laravel_two_factor::TwoFactorAuthenticatable for User {
    /// #     const TWO_FACTOR_TYPE: &'static str = "user";
    /// #     fn two_factor_account(&self) -> String { self.email.clone() }
    /// #     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
    /// # }
    /// # }
    /// # use app::User;
    /// use laravel::prelude::*;
    /// use laravel_two_factor::TwoFactorRoutes;
    ///
    /// pub fn routes(route: &mut Router) {
    ///     route.two_factor_challenge::<User>();
    /// }
    /// ```
    fn two_factor_challenge<U: TwoFactorAuthenticatable>(&mut self) -> &mut Route;
}

impl TwoFactorRoutes for Router {
    fn two_factor_challenge<U: TwoFactorAuthenticatable>(&mut self) -> &mut Route {
        self.post("/two-factor-challenge", store_challenge::<U>)
    }
}
