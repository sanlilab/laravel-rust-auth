# Logging In

- [Introduction](#introduction)
- [Verifying a login in your own handler](#verifying-a-login-in-your-own-handler)
- [The login options](#the-login-options)
- [The passkey's answer](#the-passkeys-answer)
- [What a login checks](#what-a-login-checks)
- [Errors](#errors)
- [The handlers](#the-handlers)
- [The login page](#the-login-page)

<a name="introduction"></a>
## Introduction

A passkey login takes no username. The user picks a passkey in the browser, and the passkey tells the server whose it is. It takes three steps:

1. The browser asks your server for login options, and the server answers with a random challenge.
2. The browser passes the options to `navigator.credentials.get`. The user picks a passkey and unlocks it with their fingerprint, face, or PIN, and the authenticator signs the challenge.
3. The browser sends the signature back. The server verifies it and returns the passkey's owner, and your handler decides what follows, such as logging them in.

The server's two steps are the functions `login_options` and `verify_login`. Both routes are open to guests. Register them with your `web` routes, because the ceremony's ID lives in the session. The examples use the paths from [Installation](installation.md#your-routes), `/login/passkey/options` and `/login/passkey`, which are your application's choice, and [The Browser Side](javascript.md) shows the browser's step.

<a name="verifying-a-login-in-your-own-handler"></a>
## Verifying a login in your own handler

- `laravel_passkeys::login_options(&session, &request)` starts a login, and returns the `LoginOptions` to send to the browser.
- `laravel_passkeys::verify_login::<User>(&session, &request, &credential)` verifies the browser's answer and returns the passkey's owner, without logging them in. What happens next is yours: log them in, start a [two-factor challenge](two-factor.md), record the login, or refuse them.

`LoginCredential` is the browser's answer, a field of a `#[laravel::input]` struct like any other. Both functions count the client's requests by its IPv4 address or IPv6 `/64` network, so they take the request as well. `ValidRequest<T>` gives a handler the validated input together with the request:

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
use laravel_passkeys::{LoginCredential, LoginOptions, LoginResponse};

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

pub async fn login(auth: Auth<User>, session: Session, login: ValidRequest<PasskeyLogin>) -> laravel::Result<Json<LoginResponse>> {
    let user: User = laravel_passkeys::verify_login(&session, login.request(), &login.credential).await?;
    auth.login(&user).remember(login.remember).await?;
    // Record the login...

    Ok(Json(LoginResponse::logged_in()))
}
```

`LoginResponse` is the answer the crate's own handler gives, `{ "two_factor": false }`. Answer with it, or with anything your browser code expects, such as a redirect for a form post.

Everything else on this page holds whichever handler calls the functions: the rate limits, the single-use ceremony, and every check a login makes.

<a name="the-login-options"></a>
## The login options

`login_options` returns `LoginOptions`, which serializes to WebAuthn's `CredentialRequestOptions` as JSON: a `publicKey` member, a `PublicKeyCredentialRequestOptionsJSON` with binary fields in unpadded base64url, and `mediation`:

```json
{
  "publicKey": {
    "challenge": "8-beG6mPwDNH5-ZbAsGkIFtBPcG6qv0vEvSet2y9rJE",
    "timeout": 300000,
    "rpId": "example.com",
    "allowCredentials": [],
    "userVerification": "required",
    "extensions": { "uvm": true }
  },
  "mediation": "conditional"
}
```

Pass `publicKey` to `PublicKeyCredential.parseRequestOptionsFromJSON`, or decode its binary fields yourself, and hand the result to `navigator.credentials.get`. `allowCredentials` is empty, so the browser offers every passkey the user has for your site. `mediation: "conditional"` lets a client offer them in the autofill of the username field; a client that wants a dialog instead leaves it out of its call.

The server keeps the ceremony's state for five minutes, for this session. Asking for options again replaces the session's ceremony: the earlier one is deleted, and its challenge can't be answered anymore. Each call counts against the client's [options limit](security.md#rate-limits), and a client that has used it up gets a `429` before anything is stored.

<a name="the-passkeys-answer"></a>
## The passkey's answer

`verify_login` takes the `PublicKeyCredential` that `navigator.credentials.get` returned, as its `toJSON()` serializes it: an `AuthenticationResponseJSON`, with binary fields in base64url:

```json
{
  "id": "vPa5ihz-eFHsdJxFHiS9YyJDqgNSiOyLVYxFZht2vRk",
  "rawId": "vPa5ihz-eFHsdJxFHiS9YyJDqgNSiOyLVYxFZht2vRk",
  "type": "public-key",
  "response": {
    "clientDataJSON": "...",
    "authenticatorData": "...",
    "signature": "...",
    "userHandle": "39L4qpqRQIK-_cuLEGJ2YQ"
  },
  "authenticatorAttachment": "platform",
  "clientExtensionResults": {}
}
```

The server needs `id`, `rawId`, `type`, `response.clientDataJSON`, `response.authenticatorData`, `response.signature`, and `response.userHandle`, in unpadded base64url. A discoverable passkey always returns its user handle. `clientExtensionResults` is optional, and the other members are ignored, so any client that follows WebAuthn's JSON serialization works.

<a name="what-a-login-checks"></a>
## What a login checks

`verify_login`:

1. Counts an attempt against the client's [rate limit](security.md#rate-limits), before it checks anything else.
2. Takes the ceremony's state out of the cache, so the ceremony works once.
3. Finds the stored passkey by the credential ID, and checks that it was registered for a user of type `User` under the user handle the authenticator returned.
4. Verifies the signature with the stored public key, and the challenge, the origin, the relying party ID, and user verification, with `webauthn-rs`.
5. Loads the owner with `find_for_passkey`.
6. Checks the [signature counter](security.md#the-signature-counter), and records it with `last_used_at`.
7. Starts the client's [attempts](security.md#rate-limits) over, and returns the user.

Logging the user in, with `auth.login`, regenerates the session ID.

<a name="errors"></a>
## Errors

`login_options` fails with the framework's `TooManyAttempts`, a `429` with a `Retry-After` header, when the client has used up its [requests for options](security.md#rate-limits), and then stores no ceremony.

`verify_login` fails with these. Each error renders as the status shown, as JSON for a request that expects JSON:

| Status | Error | When |
| --- | --- | --- |
| `429` | `TooManyAttempts` | The client has used up its [attempts](security.md#rate-limits). Nothing else is checked |
| `422` | `PasskeyError::NoCeremony` | There's no login waiting for this session: the options were never requested, already used, or expired, or the answer reached a server that doesn't share the [cache store](installation.md#the-cache-store). Ask for new options |
| `422` | `PasskeyError::Rejected` | The passkey isn't registered, belongs to another user type or user handle, or its owner isn't returned by `find_for_passkey`. Or its signature, challenge, origin, or user verification didn't verify, or its signature counter didn't rise |

Nobody is logged in after a failure. `Rejected` doesn't tell the client which check failed. For your logs, its source holds `webauthn-rs`'s reason when verification failed, and says so when the counter didn't rise. A deleted passkey can't log in, even though the user's device still offers it.

<a name="the-handlers"></a>
## The handlers

When the routes have nothing of their own to do, serve the crate's handlers, as [Installation](installation.md#your-routes) shows:

- `handlers::login_options` takes no body, and answers `200` with the options above.
- `handlers::login::<User>` takes `{ "credential": { ... }, "remember": false }`, where `remember` may be left out, calls `verify_login`, logs the user in, and answers `200` with `{ "two_factor": false }`. With `"remember": true`, the user gets the framework's "remember me" cookie.

A body without a `credential`, or with one that isn't WebAuthn's JSON, fails validation on `credential` or its fields, and isn't counted against the client's attempts. The handler answers JSON rather than a redirect, because a script made the request, and only your application knows where to go next: the browser code picks it, such as `/dashboard`. `two_factor` is `false` because `handlers::login` skips any [two-factor challenge](two-factor.md). A handler of your own that starts one answers `LoginResponse::two_factor_challenge()`, `{ "two_factor": true }`, and the browser goes to your challenge page instead.

<a name="the-login-page"></a>
## The login page

Offer passkeys next to the password form, with a "Log in with a passkey" button that runs the ceremony. Browsers that support conditional mediation can also offer passkeys in the autofill of the email field, as [The Browser Side](javascript.md#autofill) shows.

A passkey login doesn't go through your password login handler, so code you run there, such as recording the login, doesn't run for it. To run code of your own, serve the login with [your own handler](#verifying-a-login-in-your-own-handler) around `verify_login`.
