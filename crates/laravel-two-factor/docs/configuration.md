# Configuration and Limits

- [Configuration](#configuration)
    - [Overriding configuration in code](#overriding-configuration-in-code)
- [Checks at boot](#checks-at-boot)
- [Codes and time](#codes-and-time)
- [Rate limits](#rate-limits)
- [What the crate doesn't do](#what-the-crate-doesnt-do)

<a name="configuration"></a>
## Configuration

The crate reads these environment variables into the `TwoFactorConfig` section:

| Variable | Field | Means | Default |
| --- | --- | --- | --- |
| `TWO_FACTOR_ISSUER` | `issuer` | The name authenticator apps show above the account, such as your product's name. It can't contain `:` | `APP_NAME` |
| `TWO_FACTOR_RECOVERY_CODES` | `recovery_codes` | How many recovery codes a user gets | `8` |
| `TWO_FACTOR_WINDOW` | `window` | How many 30-second steps a code may be early or late | `1` |
| `TWO_FACTOR_ATTEMPTS_PER_MINUTE` | `attempts_per_minute` | Answers one user may submit per minute, at the challenge and when confirming. A correct answer starts the count over | `5` |
| `TWO_FACTOR_REDIRECT` | `redirect` | Where [`handlers::login`](challenge.md#the-challenge-route) sends a browser after the user passes, such as your dashboard. A page of your application, as Fortify's `home` is | `/` |

The issuer only goes into the QR code, so changing it later relabels nothing in the apps that already scanned it, and their codes keep working. `TWO_FACTOR_RECOVERY_CODES` applies when codes are generated, so users keep the number of codes they already have until they regenerate them.

<a name="overriding-configuration-in-code"></a>
### Overriding configuration in code

`TwoFactorServiceProvider` registers the section from the environment before your application's own configuration runs, so you can change a field in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_two_factor::{TwoFactorConfig, TwoFactorServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(TwoFactorServiceProvider);
    })
    .with_config(|config, _| {
        let two_factor = config.section_mut::<TwoFactorConfig>();
        two_factor.issuer = Some("Acme".to_owned());
        two_factor.recovery_codes = 10;
    });
```

Read the section anywhere with `laravel::config().section::<TwoFactorConfig>()`, or take a `Section<TwoFactorConfig>` argument in a handler.

<a name="checks-at-boot"></a>
## Checks at boot

The provider checks the settings when the application boots, so a setting that can't work stops a deployment instead of every login. Booting fails with `TwoFactorError::Configuration` and a message that names the variable when:

- `TWO_FACTOR_ATTEMPTS_PER_MINUTE` is `0`, which would throttle every answer, so no code could ever be checked.
- The issuer contains `:`, which the `otpauth://` URL can't hold. That includes an `APP_NAME` with a colon, such as `Acme: Staging`, when `TWO_FACTOR_ISSUER` isn't set: set `TWO_FACTOR_ISSUER` to a name without one.

<a name="codes-and-time"></a>
## Codes and time

A code belongs to a 30-second step of Unix time. The crate accepts the code of the current step, and of `TWO_FACTOR_WINDOW` steps before and after it, so a phone whose clock is a little off still works. With the default window of `1`, the crate accepts the previous, the current, and the next code. A window of `0` accepts only the current step, and each step you add gives an attacker more codes to guess. Spaces in a code are ignored, so `123 456` works.

Every code works once. The crate records the step of each code it accepts, at the challenge and when confirming, and rejects any later code from that step or an earlier one. So a code that someone watched the user type can't be used again, and after a user confirms their app, the next login needs the code of a later step.

The server's clock matters as much as the phone's. Keep it synchronized with NTP.

<a name="rate-limits"></a>
## Rate limits

Every answer to the [login challenge](challenge.md) and every [confirmation](enabling.md#confirming-the-app) takes an attempt before the code is checked, so concurrent answers can't all slip in before any is counted. The limits are kept per user: one for the challenge and one for confirming, so a user who mistypes on the settings page doesn't lose challenge attempts.

The framework counts attempts with a token bucket. With the default of `5` per minute, a user can submit five wrong answers at once, and then one more every 12 seconds. Once the bucket is empty, an answer gets a `429 Too Many Requests` with a `Retry-After` header and the `TooManyAttempts` error, before its code is checked. A correct answer empties the count. A body that fails [validation](challenge.md#reading-the-answer), such as one with neither field, takes no attempt.

Because the limit belongs to the user rather than the client, an attacker who knows a user's password can spend that user's challenge attempts, and the user's own answers stay throttled for as long as the attacker keeps sending wrong ones. Guessing stays slow either way: five codes at once and then one every 12 seconds, against a million possible codes. The password check in your login handler is what keeps attackers from reaching the challenge, so [throttle it](challenge.md#throttling-the-login-and-the-challenge) too.

The counters live in the default cache store. Use the `database` or `redis` store when the application runs on more than one server or process, as [Installation](installation.md#the-cache-store) explains.

<a name="what-the-crate-doesnt-do"></a>
## What the crate doesn't do

- It doesn't ask for the password before `enable`, `disable`, or `regenerate_recovery_codes`. Your handlers do, with the `current_password` validation rule.
- It doesn't remember a trusted device. Every login of a user with two-factor authentication asks for a code.
- It doesn't send codes by email or SMS. Codes come only from the authenticator app or the recovery codes.
- It doesn't notify the user when two-factor authentication is turned on or off, or when a recovery code is used. Send those notifications from your handlers.
