---
name: laravel-two-factor
description: Adds TOTP two-factor authentication with recovery codes to a Laravel for Rust application with the laravel-two-factor crate (like Fortify's two-factor authentication). Use when implementing `TwoFactorAuthenticatable`, writing the two-factor settings page, changing the login handler, adding the challenge page or route, showing or regenerating recovery codes, using the `Required` middleware, setting the `TWO_FACTOR_*` variables, or testing two-factor logins.
---

# Two-factor authentication with laravel-two-factor

## Read the installed guides first

The crate ships Markdown guides for the exact version in the application's `Cargo.lock`. From the application's root, print their directory with this skill's script, then read the guide for your task before writing code. Never guess this crate's API from Fortify.

```sh
sh .agents/skills/laravel-two-factor/scripts/docs-path.sh
```

Adjust the path if the skill is installed elsewhere, such as `.claude/skills/`. `<docs>/documentation.md` lists every guide.

| Task | Guide |
| --- | --- |
| Install, `TwoFactorAuthenticatable`, the tables, `APP_KEY`, the cache store | `installation.md` |
| `TWO_FACTOR_*` variables, boot checks, the time window, rate limits | `configuration.md` |
| `enable`, `confirm`, `disable`, `is_enabled`, `Required`, `TwoFactorError` | `enabling.md` |
| The login handler, `challenge(..).start`, the challenge route and page, `pass_challenge`, `handlers::login` | `challenge.md` |
| Showing, counting, and regenerating recovery codes | `recovery-codes.md` |
| Tests, generating codes with `totp-rs` | `testing.md` |

Logins and sessions are the framework's: read its `authentication.md`, `session.md`, and `testing.md`, which the `writing-laravel-rust-apps` skill locates.

## Rules

- Register `TwoFactorServiceProvider` in `src/app.rs`, and give every user type its own `TWO_FACTOR_TYPE`. Two types with the same name share one secret between users with the same key.
- In the login handler, check the password with `auth.validate`, never `auth.attempt`. For a user with `two_factor::is_enabled`, call `two_factor::challenge(&user).remember(..).start(&session)` and redirect to the challenge page instead of logging them in.
- The crate registers no routes. Register the challenge route yourself, in the `web` routes at a path you choose, with `handlers::login::<User>` or a handler of your own around `ChallengeAnswer::from_request` and `pass_challenge`. Write the challenge page yourself: its form posts exactly one of `code` or `recovery_code`.
- Show the QR code, the setup key, and the recovery codes once, in the response to the request that created them. Never log them, store them, put them in the session or a flash message, or send them by email.
- Ask for the password with the `current_password` rule before `enable`, `disable`, and `regenerate_recovery_codes`. The crate doesn't.
- A wrong code is a validation error on `code` or `recovery_code`, not a `TwoFactorError`. Show it next to the field.
- Use `CACHE_STORE=database` or `redis` in production: the rate limit on answers lives in the cache. Keep `APP_KEY`, and list old keys in `APP_PREVIOUS_KEYS` when rotating it: the secrets are encrypted with it.
- In tests, generate codes from `setup.setup_key()` with `totp-rs`, call `app.freeze_time()` first, and `app.travel(30.seconds())` after `confirm`, because every code works once and confirming uses one. Carry the login's session to the challenge with `with_cookies_from`.
