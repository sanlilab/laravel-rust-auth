# Registering Passkeys

- [Introduction](#introduction)
- [Registering from your own handlers](#registering-from-your-own-handlers)
- [The registration options](#the-registration-options)
- [Storing the passkey](#storing-the-passkey)
    - [The name](#the-name)
    - [What is stored](#what-is-stored)
- [Responses and errors](#responses-and-errors)
- [Asking for the password first](#asking-for-the-password-first)

<a name="introduction"></a>
## Introduction

A logged-in user registers a passkey in three steps, which `registerPasskey` from the [browser package](javascript.md) runs for you:

1. The browser posts to `POST /passkeys/options`, and the server answers with the options for a new passkey, including a random challenge.
2. The browser passes the options to `navigator.credentials.create`. The authenticator asks the user for their fingerprint, face, or PIN, creates a key pair, and signs the challenge.
3. The browser posts the result to `POST /passkeys`, and the server verifies it and stores the public key.

Both routes need a logged-in user. A guest gets the framework's unauthenticated response: a `401` for a request that expects JSON, or a redirect to the login page.

<a name="registering-from-your-own-handlers"></a>
## Registering from your own handlers

The routes are thin handlers over two functions, which your own handlers may call instead, at any path and around any work of your own:

- `laravel_passkeys::registration_options(&user, &session)` starts a registration for the user, and returns the `RegistrationOptions` to send to the browser.
- `laravel_passkeys::register(&user, &session, name, &credential)` verifies the browser's answer against that registration, stores the passkey under `name`, and returns the `RegisteredPasskey`.

`RegistrationCredential` is the browser's answer. It deserializes from the credential's JSON and works as a field of a `#[laravel::input]` struct, so `Valid<T>` reads it from the request body with your other fields:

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

A credential that isn't WebAuthn's JSON fails validation on its fields, such as `credential.rawId`, before `register` runs. Everything else this guide describes holds whichever handlers call the functions: the ceremony works once, belongs to one session and one user, and checks the name.

<a name="the-registration-options"></a>
## The registration options

`POST /passkeys/options` takes no body. It answers with WebAuthn's `CredentialCreationOptions` as JSON, `{ "publicKey": { ... } }`, with binary fields in base64url. The `RegistrationOptions` type serializes to exactly that, so any WebAuthn client, such as a native app, may pass the options to its authenticator unchanged.

The options ask for:

- A discoverable credential (`residentKey: "required"`), which the authenticator stores together with the user's handle. [Logging in](login.md) asks for no username, so the browser has to find the passkey on its own. A passkey the authenticator doesn't keep that way could never log in.
- User verification (`userVerification: "required"`): the authenticator must check the user's biometric or PIN, not only their presence.
- None of the user's existing passkeys, listed in `excludeCredentials`, so the browser refuses to register a second passkey on an authenticator that already holds one.
- A user handle, `user.id`. It's a random UUID, not the user's key, generated for the user's first passkey and reused for the others while any remain. It reveals nothing about the account.

The server keeps the state of the ceremony for five minutes, the browser's default timeout, and for this session and this user only. Asking for options again replaces the session's earlier registration. [Security Notes](security.md#ceremonies) describes how.

<a name="storing-the-passkey"></a>
## Storing the passkey

The browser posts the new credential to `POST /passkeys` as JSON:

```json
{
  "name": "MacBook",
  "credential": {
    "id": "...",
    "rawId": "...",
    "type": "public-key",
    "response": { "attestationObject": "...", "clientDataJSON": "...", "transports": ["internal"] },
    "clientExtensionResults": {}
  }
}
```

`credential` is the `PublicKeyCredential` that `navigator.credentials.create` returned, as its `toJSON()` serializes it, with binary fields in base64url. `name` may be left out. The server takes the ceremony's state out of the cache, checks that the same user asked for the options, and verifies the credential with `webauthn-rs`: the challenge, the origin, the relying party ID, and user verification. It doesn't ask for or check an attestation of the authenticator's make. Then it stores the passkey.

<a name="the-name"></a>
### The name

`name` is what the user calls the passkey, such as the device it lives on, so they can tell their passkeys apart on the [settings page](managing.md). The server trims it. When it's missing or empty, the passkey is named `Passkey`. A name over 255 characters fails validation on the `name` field, and the ceremony stays open, so the user can fix the name and send the same credential again.

<a name="what-is-stored"></a>
### What is stored

The `passkeys` table gets one row: the owner's type and key, the user handle, the name, the SHA-256 of the credential ID, and the credential as JSON. That JSON holds the public key and what the authenticator reported at registration. Nothing in it can sign a login: the private key never leaves the authenticator.

The credential ID is stored as its hash so that a unique index fits it on every database, and two users can never register the same credential.

<a name="responses-and-errors"></a>
## Responses and errors

A stored passkey answers `201 Created` with the passkey as JSON:

```json
{ "id": 7, "name": "MacBook", "created_at": "2026-12-02T10:15:00Z", "last_used_at": null }
```

| Response | Error | When |
| --- | --- | --- |
| `401` | | No user is logged in |
| `422` | Validation error on `name` | The name is over 255 characters |
| `422` | Validation error on `credential` or one of its fields | The body has no `credential`, or it isn't WebAuthn's JSON |
| `422` | `PasskeyError::NoCeremony` | There's no registration waiting for this session and user: the options were never requested, already used, expired, or requested by another user. Ask for new options |
| `422` | `PasskeyError::Rejected` | The credential didn't verify, such as a wrong challenge or origin, or no user verification. The error's source holds `webauthn-rs`'s reason |
| `409` | `PasskeyError::AlreadyRegistered` | The credential is already stored, for this user or another |
| `500` | `PasskeyError::Configuration` | `webauthn-rs` couldn't build the options |

An answer that gets past validation and the name uses the ceremony up, even when it fails to verify, so the browser asks for new options before it tries again. The browser package does so on every call.

`PasskeyError` is `#[non_exhaustive]`, so a `match` on it needs a `_` arm.

<a name="asking-for-the-password-first"></a>
## Asking for the password first

A passkey logs its owner in without a password, so registering one is as sensitive as changing the password. Someone at an unlocked computer, or with a stolen session, could add a passkey of their own and keep access after the session ends. Ask the user to confirm their password before the routes that manage passkeys, with `management_middleware`:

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
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel_passkeys::PasskeyRoutes;

/// Lets the request through when the user confirmed their password in the last 15 minutes.
#[middleware]
pub async fn password_confirmed(session: Session, request: Request, next: Next) -> laravel::Result<Response> {
    let confirmed_at: Option<i64> = session.get("auth.password_confirmed_at");
    let recent = confirmed_at.is_some_and(|at| laravel::now().timestamp().as_second() - at < 15 * 60);
    laravel::abort_unless(recent, 423)?;

    Ok(next.run(request).await)
}

pub fn routes(route: &mut Router) {
    route.passkeys::<User>().management_middleware(password_confirmed);
}
```

Your password confirmation page stores `auth.password_confirmed_at` after it checks the password with the `current_password` rule. The middleware runs after `Authenticate`, so it can rely on a logged-in user.
