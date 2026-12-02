# Logging In

- [Introduction](#introduction)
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

`remember` is optional and `false` by default. With `true`, the user gets the framework's "remember me" cookie.

The server then:

1. Counts an attempt against the client's [rate limit](security.md#rate-limits), before it reads anything else.
2. Takes the ceremony's state out of the cache, so the ceremony works once.
3. Finds the stored passkey by the credential ID, and checks that it was registered for the route's user type under the user handle the authenticator returned.
4. Verifies the signature with the stored public key, and the challenge, the origin, the relying party ID, and user verification, with `webauthn-rs`.
5. Loads the owner with `find_for_passkey`.
6. Checks the [signature counter](security.md#the-signature-counter), and records it with `last_used_at`.
7. Starts the client's [attempts](security.md#rate-limits) over.
8. Logs the user in. Logging in regenerates the session ID.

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
| `429` | `TooManyAttempts` | The client has used up its [attempts](security.md#rate-limits). Nothing else is checked |
| `422` | `the request body is invalid: ...` | The body isn't JSON of the shape above |
| `422` | `PasskeyError::NoCeremony` | There's no login waiting for this session: the options were never requested, already used, or expired, or the answer reached a server that doesn't share the [cache store](installation.md#the-cache-store). Ask for new options |
| `422` | `PasskeyError::Rejected` | The passkey isn't registered, belongs to another user type or user handle, or its owner isn't returned by `find_for_passkey`. Or its signature, challenge, origin, or user verification didn't verify, or its signature counter didn't rise |

Every failure leaves the user a guest. `Rejected` doesn't tell the client which check failed. For your logs, its source holds `webauthn-rs`'s reason when verification failed, and says so when the counter didn't rise. A deleted passkey can't log in, even though the user's device still offers it.

<a name="the-login-page"></a>
## The login page

Offer passkeys next to the password form. With the browser package, a button calls `loginWithPasskey()`, which opens the browser's passkey dialog. Browsers that support conditional mediation can also offer passkeys in the autofill of the email field, as [The Browser Package](javascript.md#autofill) shows.

A passkey login doesn't go through your login handler, so code you run there, such as recording the login, doesn't run for it. To run code of your own, [register the login route yourself](managing.md#registering-the-handlers-yourself) with a handler that calls `laravel_passkeys::handlers::login::<User>` and then does its own work.
