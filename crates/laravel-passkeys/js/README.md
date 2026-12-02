# laravel-passkeys (browser)

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Browser helpers for the Rust crate [`laravel-passkeys`](https://crates.io/crates/laravel-passkeys).
They call the routes `route.passkeys::<User>()` registers, run the browser's WebAuthn ceremony, and
send the result back. No dependencies.

```shell
npm install @sanlilab/laravel-passkeys
```

```ts
import { loginWithPasskey, registerPasskey } from "@sanlilab/laravel-passkeys";

// On the settings page, for a logged-in user...
await registerPasskey("MacBook");

// On the login page...
const { redirect } = await loginWithPasskey({ remember: true });
window.location.assign(redirect);
```

`loginWithPasskey({ autofill: true })` offers passkeys in the browser's autofill instead of a dialog;
the page needs an input with `autocomplete="username webauthn"`. When the app registers its routes
with `passkeys_with_two_factor`, check `two_factor` in the response: `redirect` is then your
two-factor challenge page.

Requests send the CSRF token from the `XSRF-TOKEN` cookie, or from a
`<meta name="csrf-token">` tag. When the server refuses a request, the helpers throw a `PasskeyError`
with the server's message and status. When the browser ends the ceremony, such as when the user
cancels the dialog or the autofill request is aborted, they throw the browser's own `DOMException`,
usually a `NotAllowedError` or an `AbortError`.

Build with `npm run build`, which writes `dist/`.
