---
name: laravel-passkeys
description: Adds passwordless login with passkeys (WebAuthn) to a Laravel for Rust application with the laravel-passkeys crate, and optionally its browser package @sanlilab/laravel-passkeys. Use when implementing `PasskeyUser`, writing or registering the passkey routes and handlers, calling `registration_options`, `register`, `login_options` or `verify_login`, configuring the relying party or the `PASSKEYS_*` variables, building the passkey settings page or login button, writing the browser side with `navigator.credentials` or `registerPasskey`/`loginWithPasskey`, combining passkeys with laravel-two-factor, deploying to more than one server, or testing passkey routes.
---

# Passkeys with laravel-passkeys

## Read the installed guides first

The crate ships Markdown guides for the exact version in the application's `Cargo.lock`. From the application's root, print their directory with this skill's script, then read the guide for your task before writing code. Never guess this crate's API from Laravel's PHP passkey packages.

```sh
sh .agents/skills/laravel-passkeys/scripts/docs-path.sh
```

Adjust the path if the skill is installed elsewhere, such as `.claude/skills/`. `<docs>/documentation.md` lists every guide.

| Task | Guide |
| --- | --- |
| Install, `PasskeyUser`, your routes and the handlers, the table, the relying party, `PASSKEYS_*`, the cache store | `installation.md` |
| `registration_options`, `register`, `RegistrationCredential`, the options and credential JSON, names, errors, password confirmation | `registering.md` |
| `login_options`, `verify_login`, `LoginCredential`, `LoginResponse`, the options and credential JSON, errors | `login.md` |
| `passkeys()`, `delete()`, `handlers::index`/`destroy`, middleware for your routes | `managing.md` |
| The wire format, the browser's `parse*FromJSON`/`toJSON()`, browser support, autofill, CSRF, the optional `@sanlilab/laravel-passkeys` | `javascript.md` |
| Asking for a laravel-two-factor code after a passkey | `two-factor.md` |
| What is stored, ceremonies, the signature counter, rate limits | `security.md` |
| Tests, the software authenticator | `testing.md` |

Sessions, caching, and CSRF are the framework's: read its `session.md`, `cache.md`, `csrf.md`, and `testing.md`, which the `writing-laravel-rust-apps` skill locates.

## Rules

- The crate registers no routes and knows no URLs. Register every route yourself, inside `routing.web`, never the `api` group: the ceremonies keep their ID in the session. Choose the paths, and pass the same URLs to the browser code.
- Wrap the management handlers (`options`, `store`, `index`, `destroy`) in `Authenticate`, and add a password confirmation there. The login functions already limit each IP with `PASSKEYS_LOGIN_OPTIONS_PER_MINUTE` and `PASSKEYS_ATTEMPTS_PER_MINUTE`; a global `Throttle` on the login routes caps all clients. Configure trusted proxies behind a load balancer.
- Use `handlers::*` when a route has nothing else to do. Otherwise write the handler around the function: `registration_options`/`register`, `login_options`/`verify_login`, `passkeys`/`delete`. Never reimplement a ceremony check; the functions hold them all.
- Declare `RegistrationCredential` or `LoginCredential` as a field of a `#[laravel::input]` struct and read it with `Valid<T>`, or `ValidRequest<T>` for the login functions, which need the request for the client's IP. Never parse the body by hand.
- `verify_login` doesn't log anyone in: call `auth.login(&user)` yourself, or start `laravel_two_factor::challenge` for users with `two_factor::is_enabled` and answer `LoginResponse::two_factor_challenge()`. There's no `two-factor` feature.
- The browser package is optional. The functions speak WebAuthn's JSON: `PublicKeyCredential.parseCreationOptionsFromJSON(options.publicKey)`, `parseRequestOptionsFromJSON`, and `credential.toJSON()` work in Chrome/Edge 129+, Firefox 119+ and Safari 18.4+. Use `@sanlilab/laravel-passkeys`, passing `optionsUrl` and `url`, or another library where those methods are missing. The browser picks where to go after a login from `{ "two_factor": bool }`.
- Give every user type its own `PASSKEY_TYPE`, and keep users out by returning `None` from `find_for_passkey`.
- Use `CACHE_STORE=database` or `redis` whenever the application runs on more than one server or process. Ceremony state and the login rate limits live in the cache, and with `memory` an answer that reaches another process fails with `NoCeremony`. `discard` breaks passkeys entirely.
- Choose the relying party ID (`PASSKEYS_RP_ID`, default `APP_URL`'s host) before users register passkeys, and never change it: passkeys bound to the old ID stop working. Use `http://localhost`, not `127.0.0.1`, in development.
- Every answer needs fresh options from the same session: never cache or reuse options.
- In tests, use `acting_as` for the management routes, and the software authenticator from `webauthn-authenticator-rs` for full ceremonies, with `APP_URL=http://localhost`. Carry the options response's cookies to the answer with `with_cookies_from`.
