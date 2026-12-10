# laravel-passkeys (browser)

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Optional browser helpers for the Rust crate [`laravel-passkeys`](https://crates.io/crates/laravel-passkeys).
They fetch options from your routes, run the browser's WebAuthn ceremony, and post the result back.
No dependencies. The crate doesn't need this package: any client that speaks its JSON, including
the browser's own `PublicKeyCredential.parseCreationOptionsFromJSON` and `toJSON()`, works too, as
the crate's guide on the browser side shows. The package helps in browsers that lack those methods.

The Laravel Go package [`passkeys`](https://github.com/sanlilab/laravel-go-auth/tree/main/passkeys)
speaks the same JSON, so these helpers work with its routes too. Its routes are at the same default
paths as the examples below.

```shell
npm install @sanlilab/laravel-passkeys
```

The crate provides no routes, so pass the URLs of your own:

```ts
import { loginWithPasskey, registerPasskey } from "@sanlilab/laravel-passkeys";

// On the settings page, for a logged-in user...
await registerPasskey({ optionsUrl: "/user/passkeys/options", url: "/user/passkeys", name: "MacBook" });

// On the login page...
const { two_factor } = await loginWithPasskey({
  optionsUrl: "/login/passkey/options",
  url: "/login/passkey",
  remember: true,
});
window.location.assign(two_factor ? "/two-factor-challenge" : "/dashboard");
```

`optionsUrl` and `url` are required: leaving one out is a TypeScript error, and a `TypeError` in plain
JavaScript. `loginWithPasskey` resolves to `{ two_factor }`, and the page picks where to go, since only
your application knows its URLs. `two_factor` is `true` when your login route started a two-factor
challenge instead of logging the user in.

`loginWithPasskey({ ..., autofill: true })` offers passkeys in the browser's autofill instead of a
dialog; the page needs an input with `autocomplete="username webauthn"`.

Requests send the CSRF token from the `XSRF-TOKEN` cookie, or from a
`<meta name="csrf-token">` tag. When the server refuses a request, the helpers throw a `PasskeyError`
with the server's message and status. When the browser ends the ceremony, such as when the user
cancels the dialog or the autofill request is aborted, they throw the browser's own `DOMException`,
usually a `NotAllowedError` or an `AbortError`.

Build with `npm run build`, which writes `dist/`.
