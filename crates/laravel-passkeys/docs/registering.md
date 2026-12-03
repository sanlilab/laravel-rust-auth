# Registering Passkeys

- [Introduction](#introduction)
- [Registering from your own handlers](#registering-from-your-own-handlers)
- [The registration options](#the-registration-options)
- [The new credential](#the-new-credential)
    - [The name](#the-name)
    - [What is stored](#what-is-stored)
- [Errors](#errors)
- [The handlers](#the-handlers)
- [Asking for the password first](#asking-for-the-password-first)

<a name="introduction"></a>
## Introduction

A logged-in user registers a passkey in three steps:

1. The browser asks your server for options, and the server answers with the options for a new passkey, including a random challenge.
2. The browser passes the options to `navigator.credentials.create`. The authenticator asks the user for their fingerprint, face, or PIN, creates a key pair, and signs the challenge.
3. The browser sends the new credential back, and the server verifies it and stores the public key.

The server's two steps are the functions `registration_options` and `register`. Which routes serve them, and which client runs the browser's step, is up to your application: [The Browser Side](javascript.md) shows the browser's own methods and the optional browser package. The examples here use the paths from [Installation](installation.md#your-routes), `/user/passkeys/options` and `/user/passkeys`, which are your application's choice.

<a name="registering-from-your-own-handlers"></a>
## Registering from your own handlers

- `laravel_passkeys::registration_options(&user, &session)` starts a registration for the user, and returns the `RegistrationOptions` to send to the browser.
- `laravel_passkeys::register(&user, &session, name, &credential)` verifies the browser's answer against that registration, stores the passkey under `name`, and returns the `RegisteredPasskey`.

`RegistrationCredential` is the browser's answer. It deserializes from [the credential's JSON](#the-new-credential) and works as a field of a `#[laravel::input]` struct, so `Valid<T>` reads it from the request body with your other fields, and you never parse the body by hand:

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
use laravel::http::Created;
use laravel::prelude::*;
use laravel_passkeys::{RegisteredPasskey, RegistrationCredential, RegistrationOptions};

#[laravel::input]
#[validate(authenticated)]
pub struct NewPasskey {
    #[validate(required, max_length(100))]
    name: String,
    credential: RegistrationCredential,
}

pub async fn options(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Json<RegistrationOptions>> {
    Ok(Json(laravel_passkeys::registration_options(&user, &session).await?))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<NewPasskey>,
) -> laravel::Result<Created<RegisteredPasskey>> {
    let passkey = laravel_passkeys::register(&user, &session, &form.name, &form.credential).await?;
    // Notify the user that a passkey was added...

    Ok(Created(passkey))
}
```

`Json<T>` reads the same struct without running its rules. A credential that isn't WebAuthn's JSON fails validation on its fields, such as `credential.rawId`, before `register` runs.

Everything else on this page holds whichever handler calls the functions: the ceremony works once, belongs to one session and one user, and checks the name.

<a name="the-registration-options"></a>
## The registration options

`registration_options` returns `RegistrationOptions`, which serializes to WebAuthn's `CredentialCreationOptions` as JSON: one `publicKey` member, a `PublicKeyCredentialCreationOptionsJSON`, with binary fields in unpadded base64url:

```json
{
  "publicKey": {
    "rp": { "name": "Acme", "id": "example.com" },
    "user": { "id": "39L4qpqRQIK-_cuLEGJ2YQ", "name": "taylor@example.com", "displayName": "Taylor" },
    "challenge": "8JQ2dMODoAEPnmqTIii56NuYBaEvHYic1hNrL96COjM",
    "pubKeyCredParams": [{ "type": "public-key", "alg": -7 }, { "type": "public-key", "alg": -257 }],
    "timeout": 300000,
    "excludeCredentials": [{ "type": "public-key", "id": "vPa5ihz-eFHsdJxFHiS9YyJDqgNSiOyLVYxFZht2vRk" }],
    "authenticatorSelection": { "residentKey": "required", "requireResidentKey": true, "userVerification": "required" },
    "attestation": "none",
    "extensions": {
      "credentialProtectionPolicy": "userVerificationRequired",
      "enforceCredentialProtectionPolicy": false,
      "uvm": true,
      "credProps": true
    }
  }
}
```

Browsers ignore extension inputs they don't support. Pass `publicKey` to `PublicKeyCredential.parseCreationOptionsFromJSON`, or decode its binary fields yourself, and hand the result to `navigator.credentials.create`.

The options ask for:

- A discoverable credential (`residentKey: "required"`), which the authenticator stores together with the user's handle. [Logging in](login.md) asks for no username, so the browser has to find the passkey on its own. A passkey the authenticator doesn't keep that way could never log in.
- User verification (`userVerification: "required"`): the authenticator must check the user's biometric or PIN, not only their presence.
- None of the user's existing passkeys, listed in `excludeCredentials`, so the browser refuses to register a second passkey on an authenticator that already holds one.
- A user handle, `user.id`. It's a random UUID, not the user's key, generated for the user's first passkey and reused for the others while any remain. It reveals nothing about the account.

The server keeps the state of the ceremony for five minutes, the browser's default timeout, for this session and this user only. Asking for options again replaces the session's earlier registration. [Security Notes](security.md#ceremonies) describes how.

<a name="the-new-credential"></a>
## The new credential

`register` takes the `PublicKeyCredential` that `navigator.credentials.create` returned, as its `toJSON()` serializes it: a `RegistrationResponseJSON`, with binary fields in base64url:

```json
{
  "id": "vPa5ihz-eFHsdJxFHiS9YyJDqgNSiOyLVYxFZht2vRk",
  "rawId": "vPa5ihz-eFHsdJxFHiS9YyJDqgNSiOyLVYxFZht2vRk",
  "type": "public-key",
  "response": {
    "clientDataJSON": "...",
    "attestationObject": "...",
    "transports": ["internal", "hybrid"],
    "authenticatorData": "...",
    "publicKey": "...",
    "publicKeyAlgorithm": -7
  },
  "authenticatorAttachment": "platform",
  "clientExtensionResults": { "credProps": { "rk": true } }
}
```

The server needs `id`, `rawId`, `type`, `response.clientDataJSON`, and `response.attestationObject`, in unpadded base64url. `response.transports` and `clientExtensionResults` are optional, an unknown transport is ignored, and so are the other members, such as `authenticatorAttachment`, so any client that follows WebAuthn's JSON serialization works.

`register` takes the ceremony's state out of the cache, checks that the same user asked for the options, and verifies the credential with `webauthn-rs`: the challenge, the origin, the relying party ID, and user verification. It doesn't ask for or check an attestation of the authenticator's make. Then it stores the passkey.

<a name="the-name"></a>
### The name

`name` is what the user calls the passkey, such as the device it lives on, so they can tell their passkeys apart on the [settings page](managing.md). `register` trims it, and names the passkey `Passkey` when it's empty. A name over 255 characters fails validation on the `name` field before the ceremony is touched, so the user can fix the name and send the same credential again. Your input struct may set a tighter limit, as the example above does.

<a name="what-is-stored"></a>
### What is stored

The `passkeys` table gets one row: the owner's type and key, the user handle, the name, the SHA-256 of the credential ID, and the credential as JSON. That JSON holds the public key and what the authenticator reported at registration. Nothing in it can sign a login: the private key never leaves the authenticator.

The credential ID is stored as its hash so that a unique index fits it on every database, and two users can never register the same credential.

<a name="errors"></a>
## Errors

`register` returns the stored `RegisteredPasskey`, or fails with one of these. Each error renders as the status shown, as JSON for a request that expects JSON:

| Status | Error | When |
| --- | --- | --- |
| `422` | Validation error on `name` | The name is over 255 characters |
| `422` | `PasskeyError::NoCeremony` | There's no registration waiting for this session and user: the options were never requested, already used, expired, or requested by another user. Ask for new options |
| `422` | `PasskeyError::Rejected` | The credential didn't verify, such as a wrong challenge or origin, or no user verification. The error's source holds `webauthn-rs`'s reason |
| `409` | `PasskeyError::AlreadyRegistered` | The credential is already stored, for this user or another |

`registration_options` fails with `PasskeyError::Configuration`, a `500`, when `webauthn-rs` can't build the options, and with a `500` when the user's stored passkeys can't be read.

An answer that gets past the name uses the ceremony up, even when it fails to verify, so the browser asks for new options before it tries again.

`PasskeyError` is `#[non_exhaustive]`, so a `match` on it needs a `_` arm.

<a name="the-handlers"></a>
## The handlers

When the routes have nothing of their own to do, serve the crate's handlers, as [Installation](installation.md#your-routes) shows:

- `handlers::options::<User>` takes no body, and answers `200` with the options above.
- `handlers::store::<User>` takes `{ "name": "MacBook", "credential": { ... } }`, where `name` may be left out, and answers `201 Created` with the stored passkey:

```json
{ "id": 7, "name": "MacBook", "created_at": "2026-12-02T10:15:00Z", "last_used_at": null }
```

A body without a `credential`, or with one that isn't WebAuthn's JSON, fails validation on `credential` or its fields. Both handlers need a logged-in user, and a guest gets the framework's unauthenticated response, a `401` for a request that expects JSON or a redirect to the login page, even on a route without `Authenticate`.

<a name="asking-for-the-password-first"></a>
## Asking for the password first

A passkey logs its owner in without a password, so registering one is as sensitive as changing the password. Someone at an unlocked computer, or with a stolen session, could add a passkey of their own and keep access after the session ends. Ask the user to confirm their password before the routes that manage passkeys, with a middleware after `Authenticate`:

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
use laravel::auth::Authenticate;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel_passkeys::handlers;

/// Lets the request through when the user confirmed their password in the last 15 minutes.
#[middleware]
pub async fn password_confirmed(session: Session, request: Request, next: Next) -> laravel::Result<Response> {
    let confirmed_at: Option<i64> = session.get("auth.password_confirmed_at");
    let recent = confirmed_at.is_some_and(|at| laravel::now().timestamp().as_second() - at < 15 * 60);
    laravel::abort_unless(recent, 423)?;

    Ok(next.run(request).await)
}

pub fn routes(route: &mut Router) {
    route.middleware((Authenticate, password_confirmed)).group(|route| {
        route.post("/user/passkeys/options", handlers::options::<User>);
        route.post("/user/passkeys", handlers::store::<User>);
        route.get("/user/passkeys", handlers::index::<User>);
        route.delete("/user/passkeys/{passkey}", handlers::destroy::<User>);
    });
}
```

Your password confirmation page stores `auth.password_confirmed_at` after it checks the password with the `current_password` rule. The middleware runs after `Authenticate`, so it can rely on a logged-in user.
