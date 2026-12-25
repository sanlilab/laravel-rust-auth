# Changelog

Notable changes to `laravel-two-factor`. A `0.y.z` release bumps `y` for a breaking change and `z` otherwise.

## 0.6.0 (2026-12-25)

### Breaking

- Requires `laravel-rust` 0.5. An application on `laravel-rust` 0.4 stays on `laravel-two-factor` 0.5.

No public item, migration, route or variable changes.

## 0.5.0 (2026-12-25)

### Breaking

- Requires `laravel-rust` 0.4. An application on `laravel-rust` 0.3 stays on `laravel-two-factor` 0.4.

No public item, migration, route or variable changes.

## 0.4.0 (2026-12-14)

### Breaking

- Requires `laravel-rust` 0.3. An application on `laravel-rust` 0.2 stays on `laravel-two-factor` 0.3.

### Changed

- Requires `qrcode` 0.15.

No public item, migration, route or variable changes.

## 0.3.0 (2026-12-06)

### Breaking

- Requires `laravel-rust` 0.2. An application on `laravel-rust` 0.1 stays on `laravel-two-factor` 0.2.

No public item, migration, route or variable changes.

## 0.2.0 (2026-12-03)

### Breaking

- The crate registers no routes. `TwoFactorRoutes`, `PendingTwoFactorRoutes` and the `POST /two-factor-challenge` route they added are gone. Serve `handlers::login` at a path of your own, or write your own handler around `ChallengeAnswer::from_request` and `pass_challenge`:

  ```rust,ignore
  // 0.1
  use laravel_two_factor::TwoFactorRoutes;
  route.two_factor_challenge::<User>().middleware(Throttle::per_minute(10));

  // 0.2
  use laravel_two_factor::handlers;
  route
      .post("/two-factor-challenge", handlers::login::<User>)
      .middleware(Throttle::per_minute(10));
  ```

`TWO_FACTOR_REDIRECT` stays: it's the page of the application that `handlers::login` sends a browser to after the challenge, as Fortify's `home` is.

## 0.1.0 (2026-12-03)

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
