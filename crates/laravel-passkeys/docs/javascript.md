# The Browser Package

- [Introduction](#introduction)
- [Installation](#installation)
- [Registering a passkey](#registering-a-passkey)
- [Logging in](#logging-in)
    - [Autofill](#autofill)
- [Options](#options)
- [CSRF protection](#csrf-protection)
- [Errors](#errors)

<a name="introduction"></a>
## Introduction

`@sanlilab/laravel-passkeys` is a small TypeScript package for the browser side of the passkey routes. Each helper asks your server for options, runs the browser's WebAuthn ceremony, and posts the result back. It converts between WebAuthn's binary fields and the base64url JSON the server speaks, and has no dependencies. Its source is in the crate's repository, in `crates/laravel-passkeys/js`.

A native app, or a frontend that already uses another WebAuthn library, can skip the package: the options the server returns are WebAuthn's standard JSON, and the bodies it accepts are described in [Registering Passkeys](registering.md#storing-the-passkey) and [Logging In](login.md#verifying-the-passkey).

<a name="installation"></a>
## Installation

```shell
npm install @sanlilab/laravel-passkeys
```

The package is an ES module with TypeScript types, for your bundler, such as Vite.

<a name="registering-a-passkey"></a>
## Registering a passkey

On the settings page, for a logged-in user, call `registerPasskey` with the name the user chose. It resolves to the stored passkey, as `POST /passkeys` answers it:

```ts
import { registerPasskey } from "@sanlilab/laravel-passkeys";

const passkey = await registerPasskey("MacBook");
// { id: 7, name: "MacBook", created_at: "...", last_used_at: null }
```

Without a name, the server names the passkey `Passkey`.

<a name="logging-in"></a>
## Logging in

On the login page, call `loginWithPasskey`, such as from a "Log in with a passkey" button. It opens the browser's passkey dialog, and resolves to where the browser should go next:

```ts
import { loginWithPasskey } from "@sanlilab/laravel-passkeys";

const { redirect, two_factor } = await loginWithPasskey({ remember: true });
window.location.assign(redirect);
```

`two_factor` is `true` only when the routes come from `passkeys_with_two_factor` and the user still owes a code. `redirect` is then your two-factor challenge page, as [Passkeys and Two-Factor Authentication](two-factor.md) explains, so following `redirect` works either way.

`browserSupportsPasskeys()` returns whether the browser has WebAuthn at all. Hide the passkey button when it's `false`.

<a name="autofill"></a>
### Autofill

Browsers that support conditional mediation can offer passkeys in the autofill of the username field, without a button. Give the field `autocomplete="username webauthn"`:

```html
<input type="email" name="email" autocomplete="username webauthn">
```

Then start a login with `autofill: true` when the page loads. It waits until the user picks a passkey from the autofill. Abort it with a `signal` when the user logs in with their password instead:

```ts
import { browserSupportsAutofill, loginWithPasskey } from "@sanlilab/laravel-passkeys";

const controller = new AbortController();

if (await browserSupportsAutofill()) {
  loginWithPasskey({ autofill: true, signal: controller.signal })
    .then(({ redirect }) => window.location.assign(redirect))
    .catch((error) => {
      if (error.name !== "AbortError") throw error;
    });
}

document.querySelector("form")?.addEventListener("submit", () => controller.abort());
```

The login options last five minutes on the server. When the user picks a passkey later than that, the helper throws a `PasskeyError` with status `422`, or the browser's `NotAllowedError` when the browser enforces the timeout itself, so start a new autofill request after an error.

<a name="options"></a>
## Options

Both helpers take these options, `registerPasskey` as its second argument:

| Option | Type | Means | Default |
| --- | --- | --- | --- |
| `prefix` | `string` | The path the passkey routes live under. The helpers post to `{prefix}/options`, `{prefix}`, `{prefix}/login/options`, and `{prefix}/login` | `"/passkeys"` |
| `headers` | `Record<string, string>` | Extra headers for every request, such as a CSRF token your application sends its own way | none |

`loginWithPasskey` also takes:

| Option | Type | Means | Default |
| --- | --- | --- | --- |
| `remember` | `boolean` | Give the user the "remember me" cookie | `false` |
| `autofill` | `boolean` | Offer passkeys in the autofill instead of a dialog | `false` |
| `signal` | `AbortSignal` | Cancels the ceremony, such as a pending autofill request | none |

Requests are `POST`s with `credentials: "same-origin"`, so the session cookie goes along, and with `Accept: application/json`, so the server answers errors as JSON.

<a name="csrf-protection"></a>
## CSRF protection

The passkey routes are `web` routes, so the framework's CSRF protection covers them. The helpers send the token on their own: the `XSRF-TOKEN` cookie's value in an `X-XSRF-TOKEN` header, or, without that cookie, the content of a `<meta name="csrf-token">` tag in an `X-CSRF-TOKEN` header. The framework's `csrf.md` guide describes both. Headers you pass in `headers` go last, so they replace a header of the same name.

<a name="errors"></a>
## Errors

The helpers reject in two ways:

- When the server refuses a request, they throw a `PasskeyError` with the server's message and the HTTP `status`, such as `422` for a passkey that didn't verify or `429` for too many attempts. They also throw a `PasskeyError`, without a `status`, when the browser returns no passkey.
- When the browser ends the ceremony itself, they throw the browser's own `DOMException`: usually `NotAllowedError` when the user cancels the dialog or it times out, `AbortError` when your `signal` aborts it, and `InvalidStateError` when the user tries to register a second passkey on an authenticator that already holds one of theirs.

```ts
import { PasskeyError, registerPasskey } from "@sanlilab/laravel-passkeys";

try {
  await registerPasskey("MacBook");
} catch (error) {
  if (error instanceof PasskeyError) {
    showMessage(`The server refused the passkey: ${error.message}`);
  } else if (error instanceof DOMException && error.name === "NotAllowedError") {
    // The user cancelled.
  } else {
    throw error;
  }
}
```
