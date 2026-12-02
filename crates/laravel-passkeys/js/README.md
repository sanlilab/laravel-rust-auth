# laravel-passkeys (browser)

Browser helpers for the Rust crate [`laravel-passkeys`](https://crates.io/crates/laravel-passkeys).
They call the routes `route.passkeys::<User>()` registers, run the browser's WebAuthn ceremony, and
send the result back. No dependencies.

```shell
npm install laravel-passkeys
```

```ts
import { loginWithPasskey, registerPasskey } from "laravel-passkeys";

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
`<meta name="csrf-token">` tag. Failures throw a `PasskeyError` with the server's message and status.

Build with `npm run build`, which writes `dist/`.
