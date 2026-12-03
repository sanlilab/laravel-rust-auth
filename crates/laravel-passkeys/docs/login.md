# Logging In

- [Introduction](#introduction)
- [Verifying a login in your own handler](#verifying-a-login-in-your-own-handler)
- [The login options](#the-login-options)
- [Verifying the passkey](#verifying-the-passkey)
- [The response](#the-response)
- [Errors](#errors)
- [The login page](#the-login-page)

<a name="introduction"></a>
## Introduction

A passkey login takes no username. The user picks a passkey in the browser, and the passkey tells the server whose it is. `loginWithPasskey` from the [browser package](javascript.md) runs the three steps:

1. The browser posts to `POST /passkeys/login/options`, and the server answers with a random challenge.
2. The browser passes the options to `navigator.credentials.get`. The user picks a passkey and unlocks it with their fingerprint, face, or PIN, and the authenticator signs the challenge.
3. The browser posts the signature to `POST /passkeys/login`. The server verifies it, logs the passkey's owner in, and answers where to go next.

Both routes are open to guests. Register them with your `web` routes, because the ceremony's ID lives in the session.

<a name="verifying-a-login-in-your-own-handler"></a>
## Verifying a login in your own handler

The routes are thin handlers over two functions, which your own handlers may call instead:

- `laravel_passkeys::login_options(&session, &request)` starts a login, and returns the `LoginOptions` to send to the browser.
- `laravel_passkeys::verify_login::<User>(&session, &request, &credential)` verifies the browser's answer and returns the passkey's owner, without logging them in. What happens next is yours: log them in, start a two-factor challenge, record the login, or refuse them.

`LoginCredential` is the browser's answer, a field of a `#[laravel::input]` struct like any other. Both functions count the client's requests by its IP address, so they take the request too. `ValidRequest<T>` gives a handler the validated input and the request at once:

```rust
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }
# impl laravel_passkeys::PasskeyUser for User {
#     const PASSKEY_TYPE: &'static str = "user";
#     fn passkey_username(&self) -> String { self.email.clone() }
#     async fn find_for_passkey(id: i64) -> laravel::Result<Option<Self>> { Self::find(id).await }
# }
# }
# use app::User;
use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use laravel_passkeys::{LoginCredential, LoginOptions};

#[laravel::input]
#[validate(anyone)]
pub struct PasskeyLogin {
    credential: LoginCredential,
    #[serde(default)]
    remember: bool,
}

pub async fn options(session: Session, request: Request) -> laravel::Result<Json<LoginOptions>> {
    Ok(Json(laravel_passkeys::login_options(&session, &request).await?))
}

pub async fn login(auth: Auth<User>, session: Session, login: ValidRequest<PasskeyLogin>) -> laravel::Result<Redirect> {
    let user: User = laravel_passkeys::verify_login(&session, login.request(), &login.credential).await?;
    auth.login(&user).remember(login.remember).await?;
    // Record the login...

    Ok(Redirect::to("/dashboard"))
}
```

Everything else this guide describes holds whichever handlers call the functions: the rate limits, the single-use ceremony, and every check a login makes.

<a name="the-login-options"></a>
## The login options

`POST /passkeys/login/options` takes no body. It answers with WebAuthn's `CredentialRequestOptions` as JSON, which the `LoginOptions` type serializes to: `{ "publicKey": { "challenge": ..., "userVerification": "required", ... }, "mediation": "conditional" }`, with binary fields in base64url. `allowCredentials` is empty, so the browser offers every passkey the user has for your site. `mediation: "conditional"` lets a client offer them in the autofill of the username field. The browser package sends it only when you ask for autofill.

The server keeps the ceremony's state for five minutes, for this session. Asking for options again replaces the session's ceremony: the earlier one is deleted, and its challenge can't be answered anymore. Each request counts against the client's [options limit](security.md#rate-limits), and a client that has used it up gets a `429` before anything is stored.

<a name="verifying-the-passkey"></a>
## Verifying the passkey

The browser posts the signed assertion to `POST /passkeys/login` as JSON:

```json
{
  "credential": {
    "id": "...",
    "rawId": "...",
    "type": "public-key",
    "response": { "authenticatorData": "...", "clientDataJSON": "...", "signature": "...", "userHandle": "..." },
    "clientExtensionResults": {}
  },
  "remember": false
}
```

`credential` is the `PublicKeyCredential` that `navigator.credentials.get` returned, as its `toJSON()` serializes it, with binary fields in base64url. `remember` is optional and `false` by default. With `true`, the user gets the framework's "remember me" cookie.

The route validates the body, then `verify_login`:

1. Counts an attempt against the client's [rate limit](security.md#rate-limits), before it checks anything else.
2. Takes the ceremony's state out of the cache, so the ceremony works once.
3. Finds the stored passkey by the credential ID, and checks that it was registered for the route's user type under the user handle the authenticator returned.
4. Verifies the signature with the stored public key, and the challenge, the origin, the relying party ID, and user verification, with `webauthn-rs`.
5. Loads the owner with `find_for_passkey`.
6. Checks the [signature counter](security.md#the-signature-counter), and records it with `last_used_at`.
7. Starts the client's [attempts](security.md#rate-limits) over, and returns the user.

The route then logs the user in. Logging in regenerates the session ID.

<a name="the-response"></a>
## The response

A successful login answers `200` with a `LoginResponse` as JSON:

```json
{ "redirect": "/", "two_factor": false }
```

`redirect` is `PASSKEYS_REDIRECT`, `/` by default. The route answers JSON rather than a redirect because a script made the request: send the browser on with `window.location.assign(redirect)`.

`two_factor` is `false` with the routes `passkeys` registers, because a passkey [skips the two-factor challenge](two-factor.md). With `passkeys_with_two_factor`, it's `true` for a user who still owes a code, and `redirect` is then your challenge page.

<a name="errors"></a>
## Errors

`POST /passkeys/login/options` answers `429` with the framework's `TooManyAttempts` error when the client has used up its [requests for options](security.md#rate-limits), and then stores no ceremony.

`POST /passkeys/login` fails with these:

| Response | Error | When |
| --- | --- | --- |
| `422` | Validation error on `credential` or one of its fields | The body has no `credential`, or it isn't WebAuthn's JSON. The attempt isn't counted |
| `429` | `TooManyAttempts` | The client has used up its [attempts](security.md#rate-limits). Nothing else is checked |
| `422` | `PasskeyError::NoCeremony` | There's no login waiting for this session: the options were never requested, already used, or expired, or the answer reached a server that doesn't share the [cache store](installation.md#the-cache-store). Ask for new options |
| `422` | `PasskeyError::Rejected` | The passkey isn't registered, belongs to another user type or user handle, or its owner isn't returned by `find_for_passkey`. Or its signature, challenge, origin, or user verification didn't verify, or its signature counter didn't rise |

Every failure leaves the user a guest. `Rejected` doesn't tell the client which check failed. For your logs, its source holds `webauthn-rs`'s reason when verification failed, and says so when the counter didn't rise. A deleted passkey can't log in, even though the user's device still offers it.

<a name="the-login-page"></a>
## The login page

Offer passkeys next to the password form. With the browser package, a button calls `loginWithPasskey()`, which opens the browser's passkey dialog. Browsers that support conditional mediation can also offer passkeys in the autofill of the email field, as [The Browser Package](javascript.md#autofill) shows.

A passkey login doesn't go through your password login handler, so code you run there, such as recording the login, doesn't run for it. To run code of your own, serve the login with [your own handler](#verifying-a-login-in-your-own-handler) around `verify_login`.
