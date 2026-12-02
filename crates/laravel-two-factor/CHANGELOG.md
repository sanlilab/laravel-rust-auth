# Changelog

Notable changes to `laravel-two-factor`. A `0.y.z` release bumps `y` for a breaking change and `z` otherwise.

## 0.1.0 (unreleased)

The first release.

- `enable` returns the QR code, the setup key and the recovery codes, `confirm` turns two-factor authentication on with the first code, and `disable`, `is_enabled`, `regenerate_recovery_codes` and `remaining_recovery_codes` manage it. The secret is encrypted with the application's encrypter, and recovery codes are stored as SHA-256 hashes. `enable` never replaces a confirmed secret, even when a confirmation lands at the same moment.
- `challenge(&user).start(&session)` holds a login for its second factor under a new session ID. `pass_challenge` checks a `ChallengeAnswer`, either a `Code` or a `RecoveryCode`, and logs the user in. `ChallengeAnswer::from_request` reads Fortify's `code` or `recovery_code` field and fails validation when a body has both or neither.
- `TwoFactorRoutes::two_factor_challenge` registers `POST /two-factor-challenge`, handled by `handlers::login`, and lets the application give it middleware first.
- Each code works once, and a code from a time step before one already used is rejected. Each recovery code works once. Every answer to a challenge or a confirmation takes an attempt from `TWO_FACTOR_ATTEMPTS_PER_MINUTE` before it's checked, and a correct answer starts the count over.
- Codes are checked with the secret alone, so the issuer and account name only go into the `otpauth://` URL. An issuer with `:` stops the application from booting, and `enable` fails with `TwoFactorError::InvalidAccountName` for an account name with one.
- The `Required` middleware lets through only users with two-factor authentication enabled, and can redirect the others to a setup page.
- `TwoFactorServiceProvider` registers the `TWO_FACTOR_*` configuration and the migrations, and stops the boot when the settings can't work.
- Guides in `docs/`, shipped in the crate so they match the installed version: installation, configuration and limits, enabling and confirming, the login challenge, recovery codes, and testing. Their Rust examples compile as doctests.
- An Agent Skill in `skills/laravel-two-factor/`, also shipped in the crate, that points coding agents at the installed guides with `scripts/docs-path.sh`. Install it with `npx skills add sanlilab/laravel-rust-auth --skill laravel-two-factor`.
