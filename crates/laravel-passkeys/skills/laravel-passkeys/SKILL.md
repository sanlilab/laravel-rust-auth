---
name: laravel-passkeys
description: Adds passwordless login with passkeys (WebAuthn) to a Laravel for Rust application with the laravel-passkeys crate and its browser package @sanlilab/laravel-passkeys. Use when implementing `PasskeyUser`, registering the passkey routes, configuring the relying party or the `PASSKEYS_*` variables, building the passkey settings page or login button, calling `registerPasskey` or `loginWithPasskey`, combining passkeys with laravel-two-factor, deploying to more than one server, or testing passkey routes.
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
| Install, `PasskeyUser`, the routes, the table, the relying party, `PASSKEYS_*`, the cache store | `installation.md` |
| `registration_options`, `register`, `RegistrationCredential`, names, errors, password confirmation | `registering.md` |
| `login_options`, `verify_login`, `LoginCredential`, the response, errors | `login.md` |
| Listing and deleting, `passkeys()`, `delete()`, route middleware, custom paths | `managing.md` |
| `@sanlilab/laravel-passkeys`: `registerPasskey`, `loginWithPasskey`, autofill, CSRF | `javascript.md` |
| The `two-factor` feature and `passkeys_with_two_factor` | `two-factor.md` |
| What is stored, ceremonies, the signature counter, rate limits | `security.md` |
| Tests, the software authenticator | `testing.md` |

Sessions, caching, and CSRF are the framework's: read its `session.md`, `cache.md`, `csrf.md`, and `testing.md`, which the `writing-laravel-rust-apps` skill locates.

## Rules

- Register `PasskeysServiceProvider`, and `route.passkeys::<User>()` inside `routing.web`, never the `api` group: the ceremonies keep their ID in the session.
- Give every user type its own `PASSKEY_TYPE`, and keep users out by returning `None` from `find_for_passkey`.
- Use `CACHE_STORE=database` or `redis` whenever the application runs on more than one server or process. Ceremony state and the login rate limits live in the cache, and with `memory` an answer that reaches another process fails with `NoCeremony`. `discard` breaks passkeys entirely.
- Choose the relying party ID (`PASSKEYS_RP_ID`, default `APP_URL`'s host) before users register passkeys, and never change it: passkeys bound to the old ID stop working. Use `http://localhost`, not `127.0.0.1`, in development.
- To run code of your own around a registration or a login, write the handler around `registration_options`/`register` or `login_options`/`verify_login`. Declare the credential as a field of a `#[laravel::input]` struct and read it with `Valid<T>`, or `ValidRequest<T>` for the login functions, which need the request; never parse the body by hand. `verify_login` doesn't log anyone in: call `auth.login` yourself.
- Use the browser package, or send the exact bodies the guides describe. Every answer needs fresh options from the same session: never cache or reuse options.
- Put a password confirmation in `management_middleware`. The crate already limits both login routes per IP, with `PASSKEYS_LOGIN_OPTIONS_PER_MINUTE` and `PASSKEYS_ATTEMPTS_PER_MINUTE`; a `Throttle` in `login_middleware` is for a cap across all clients. Configure trusted proxies behind a load balancer.
- A passkey login skips the two-factor challenge. Only `passkeys_with_two_factor`, with the `two-factor` feature, asks for the code, and its response then has `"two_factor": true`. Follow `redirect` in the browser either way.
- When the routes live under a prefix, such as inside `route.prefix("/account")`, pass the matching `prefix` to the browser helpers, such as `{ prefix: "/account/passkeys" }`.
- In tests, use `acting_as` for the management routes, and the software authenticator from `webauthn-authenticator-rs` for full ceremonies, with `APP_URL=http://localhost`. Carry the options response's cookies to the answer with `with_cookies_from`.
