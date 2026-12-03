# The Login Challenge

- [Introduction](#introduction)
- [Starting a challenge](#starting-a-challenge)
- [The challenge page](#the-challenge-page)
- [The challenge route](#the-challenge-route)
    - [Reading the answer](#reading-the-answer)
    - [Passing the challenge](#passing-the-challenge)
    - [When an answer fails](#when-an-answer-fails)
- [The challenge handler](#the-challenge-handler)
- [Throttling the login and the challenge](#throttling-the-login-and-the-challenge)
- [How long a pending login lasts](#how-long-a-pending-login-lasts)

<a name="introduction"></a>
## Introduction

A login with two-factor authentication takes two requests:

1. Your login form posts the email and password to your login handler. When they're right and the user has two-factor authentication on, the handler starts a challenge instead of logging the user in, and sends the browser to your challenge page.
2. The challenge page posts a code from the authenticator app, or a recovery code, to your challenge route. When it's right, the route logs the user in.

The crate registers no routes. Both routes are your application's, at the paths you choose: the examples on this page use `/login` and `/two-factor-challenge`, the paths Fortify uses.

Between the two, the user is a guest. The session holds only a pending login: who passed the password check, and whether to remember them.

<a name="starting-a-challenge"></a>
## Starting a challenge

In your login handler, check the password with `auth.validate`, which doesn't log anyone in. Then start a challenge for a user with two-factor authentication, and log the others in as usual:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_two_factor::TwoFactorAuthenticatable for User {
#     const TWO_FACTOR_TYPE: &'static str = "user";
#     fn two_factor_account(&self) -> String { self.email.clone() }
#     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel_two_factor as two_factor;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

pub async fn login(auth: Auth<User>, session: Session, Valid(form): Valid<Login>) -> laravel::Result<Redirect> {
    let Some(user) = auth.validate(&form.email, &form.password).await? else {
        invalid!(email => "These credentials do not match our records.");
    };

    if two_factor::is_enabled(&user).await? {
        two_factor::challenge(&user).remember(form.remember).start(&session)?;

        return Ok(Redirect::to("/two-factor-challenge"));
    }

    auth.login(&user).remember(form.remember).await?;

    Ok(Redirect::to("/dashboard"))
}
```

Never call `auth.attempt` or `auth.login` for a user with two-factor authentication on: either logs them in with the password alone.

`start` regenerates the session ID before it stores the pending login. A session ID that an attacker planted in the browser before the password was checked can't answer the challenge. `remember(true)` gives the user a "remember me" cookie once they pass the challenge, and it's `false` by default. Calling `challenge` alone does nothing until you call `start`, and the compiler warns when you don't.

<a name="the-challenge-page"></a>
## The challenge page

The page with the challenge form is yours. It has a field for the six-digit `code`, and a way to switch to a `recovery_code` field for a user who has lost their app. These are the field names Laravel Fortify's form uses. The form posts one of them to the challenge route.

`two_factor::has_pending_challenge(&session)` tells the page whether a login is waiting, so it can send everyone else back to the login page:

```rust
use laravel::prelude::*;
use laravel_two_factor as two_factor;

pub async fn show(session: Session) -> Response {
    if !two_factor::has_pending_challenge(&session) {
        return Response::new(Redirect::to("/login"));
    }

    // Render the form, which posts `code` or `recovery_code` to your challenge route...
    Response::new("Enter the code from your authenticator app.")
}
```

<a name="the-challenge-route"></a>
## The challenge route

The challenge route reads the answer with `ChallengeAnswer::from_request`, and passes the challenge with `two_factor::pass_challenge`, which checks the answer against the session's pending login, logs the user in, and returns them. What happens next is your handler's, such as redirecting to the page the user first asked for. Register it with your `web` routes, because it needs the session:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_two_factor::TwoFactorAuthenticatable for User {
#     const TWO_FACTOR_TYPE: &'static str = "user";
#     fn two_factor_account(&self) -> String { self.email.clone() }
#     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
# async fn login() {}
# async fn show() {}
use laravel::auth::Auth;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel_two_factor::{self as two_factor, ChallengeAnswer};

pub async fn answer(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Redirect> {
    let answer = ChallengeAnswer::from_request(&request).await?;
    two_factor::pass_challenge(&auth, &session, &answer).await?;

    Ok(Redirect::intended(dashboard, ()))
}

async fn dashboard() -> &'static str {
    "Dashboard"
}

pub fn routes(route: &mut Router) {
    route.post("/login", login);
    route.get("/two-factor-challenge", show);
    route
        .post("/two-factor-challenge", answer)
        .middleware(Throttle::per_minute(10).bucket("two-factor-challenge"));
}
```

<a name="reading-the-answer"></a>
### Reading the answer

`ChallengeAnswer::from_request` reads exactly one of these fields from the body, as a form or as JSON:

| Field | Holds |
| --- | --- |
| `code` | The code from the authenticator app. Spaces are ignored |
| `recovery_code` | One of the user's [recovery codes](recovery-codes.md). Surrounding spaces are ignored |

A body with both fields, or with neither, fails validation before any code is checked, so it takes none of the user's [attempts](configuration.md#rate-limits). A field with only spaces counts as missing.

`ChallengeAnswer` is an enum of `Code(String)` and `RecoveryCode(String)`, so you can also build one from input of your own shape. Its `Debug` output hides the code.

<a name="passing-the-challenge"></a>
### Passing the challenge

When the answer is right, `pass_challenge`:

1. Records the code's time step as used, or marks the recovery code used, so the same code can't log in again.
2. Clears the user's failed attempts.
3. Removes the pending login from the session, and logs the user in, with a "remember me" cookie when the challenge asked for one. Logging in regenerates the session ID again.
4. Returns the user.

<a name="when-an-answer-fails"></a>
### When an answer fails

| Answer | Response |
| --- | --- |
| A wrong, expired, or used code | A validation error on `code`: "The provided two-factor authentication code was invalid." The browser goes back with the message, and a JSON client gets a `422` |
| A wrong or used recovery code | A validation error on `recovery_code`: "The provided two-factor recovery code was invalid." |
| Both fields, or neither | A validation error on `code`, and on `recovery_code` too when both are missing, with the framework's validation messages |
| Any answer once the user's attempts are used up | `429 Too Many Requests` with `Retry-After`, and the framework's `TooManyAttempts` error. The code isn't checked |
| Any answer without a pending login | `401` with `TwoFactorError::NoPendingLogin` |
| Any answer after the user's two-factor authentication was turned off | `409` with `TwoFactorError::NotEnabled` |

A failed answer leaves the pending login in place, so the user can try again on the same page. A `401` also answers a pending login whose user `find_for_two_factor` no longer returns, such as an account suspended meanwhile.

<a name="the-challenge-handler"></a>
## The challenge handler

When the route has nothing of its own to do, serve the crate's handler instead of writing one. `laravel_two_factor::handlers::login::<User>` reads the answer and passes the challenge as above, then redirects a browser to `TWO_FACTOR_REDIRECT`, `/` by default, and answers a request that expects JSON with `204 No Content`. It fails the same ways:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_two_factor::TwoFactorAuthenticatable for User {
#     const TWO_FACTOR_TYPE: &'static str = "user";
#     fn two_factor_account(&self) -> String { self.email.clone() }
#     async fn find_for_two_factor(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel_two_factor::handlers;

pub fn routes(route: &mut Router) {
    route
        .post("/two-factor-challenge", handlers::login::<User>)
        .middleware(Throttle::per_minute(10).bucket("two-factor-challenge"));
}
```

`TWO_FACTOR_REDIRECT` is a page of your application, such as your dashboard, as Fortify's `home` setting is. Laravel for Rust names a route by its handler, as `route:list` shows, so link to the route with `route!(laravel_two_factor::handlers::login::<User>)`.

<a name="throttling-the-login-and-the-challenge"></a>
## Throttling the login and the challenge

The crate limits wrong answers per user, as [Rate limits](configuration.md#rate-limits) describes. Two more limits are yours:

- Throttle failed passwords in your login handler, as the framework's `authentication.md` guide shows in Throttling login attempts. A second factor doesn't make a weak password check safe: an attacker who gets past it can spend the user's challenge attempts, and the user's own answers stay throttled for as long as the attacker keeps sending wrong ones.
- Give the challenge route a `Throttle` per client, as [the routes above](#the-challenge-route) do, so one client's answers are limited across every pending login it holds, on top of each user's own limit.

<a name="how-long-a-pending-login-lasts"></a>
## How long a pending login lasts

A pending login lasts until the user passes the challenge or the session ends, after `SESSION_LIFETIME` minutes of inactivity. A new challenge in the same session replaces it. It never logs anyone in by itself: every way out of it needs a correct code or recovery code.
