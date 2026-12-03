# laravel-passkeys

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Passwordless login with passkeys for [Laravel for Rust](https://github.com/laravel/rust-framework), built on [`webauthn-rs`](https://crates.io/crates/webauthn-rs).

Users register passkeys from their settings page, then log in with Face ID, Touch ID, Windows Hello, a password manager, or a security key, without typing a username. The routes are opt-in, the server stores only public keys in a `passkeys` table, each ceremony works once, and logins are rate limited. A small TypeScript package, [`@sanlilab/laravel-passkeys`](https://github.com/sanlilab/laravel-rust-auth/tree/main/crates/laravel-passkeys/js), runs the browser side.

## Installation

```shell
cargo add laravel-passkeys
```

Implement `PasskeyUser` for your user, register the provider, and add the routes to your `web` routes:

```rust,no_run
# mod app {
# use laravel::auth::{Authenticatable, RememberToken};
# use laravel::hash::PasswordHash;
# use laravel::model::model;
# #[model]
# #[derive(Authenticatable)]
# pub struct User {
#     pub id: i64,
#     pub email: String,
#     #[serde(skip)]
#     pub password: PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<RememberToken>,
# }
use laravel_passkeys::PasskeyUser;

impl PasskeyUser for User {
    const PASSKEY_TYPE: &'static str = "user";

    fn passkey_username(&self) -> String {
        self.email.clone()
    }

    async fn find_for_passkey(id: i64) -> laravel::Result<Option<Self>> {
        Self::find(id).await
    }
}
# }
# use app::User;
use laravel::Application;
use laravel_passkeys::{PasskeyRoutes, PasskeysServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(PasskeysServiceProvider);
    })
    .with_routing(|routing, _| {
        routing.web(|route| {
            route.passkeys::<User>();
        });
    });
```

Then run `laravel migrate` to create the `passkeys` table. The relying party defaults to your `APP_URL`, and the application doesn't boot when the settings can't work. With more than one server, use a shared cache store (`CACHE_STORE=database` or `redis`): a ceremony's state waits there between its two requests.

## Example

`route.passkeys::<User>()` registers six routes, for registering, listing, and deleting the logged-in user's passkeys, and for logging in. In the browser, two helpers call them:

```ts
import { loginWithPasskey, registerPasskey } from "@sanlilab/laravel-passkeys";

// On the settings page, for a logged-in user...
await registerPasskey("MacBook");

// On the login page...
const { redirect } = await loginWithPasskey({ remember: true });
window.location.assign(redirect);
```

The routes are thin handlers over four functions, `registration_options`, `register`, `login_options`, and `verify_login`, which your own handlers may call instead. `verify_login` returns the passkey's owner without logging them in, so your handler decides what follows.

A passkey login skips the [`laravel-two-factor`](https://crates.io/crates/laravel-two-factor) challenge, because the authenticator already checked the user's biometric or PIN. The `two-factor` feature asks for the code after a passkey too.

## Documentation

The guides cover every option, error, and limit. They ship inside the crate, in its `docs/` directory, so the copy in your Cargo registry matches the version in your `Cargo.lock`.

- [Installation and Configuration](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/installation.md): your user type, the routes, the table, the relying party, the `PASSKEYS_*` variables, and the cache store.
- [Registering Passkeys](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/registering.md): `registration_options` and `register`, the options, the request, what is stored, errors, and password confirmation.
- [Logging In](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/login.md): `login_options` and `verify_login`, the options, what a login checks, the response, and errors.
- [Managing Passkeys](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/managing.md): listing and deleting, a settings page of your own, middleware, and registering the handlers yourself.
- [The Browser Package](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/javascript.md): `registerPasskey`, `loginWithPasskey`, autofill, CSRF, and errors.
- [Passkeys and Two-Factor Authentication](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/two-factor.md): the `two-factor` feature and `passkeys_with_two_factor`.
- [Security Notes](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/security.md): what is stored, ceremonies, the shared cache, the signature counter, and rate limits.
- [Testing](https://github.com/sanlilab/laravel-rust-auth/blob/main/crates/laravel-passkeys/docs/testing.md): tests without an authenticator, and a software authenticator for full ceremonies.

## Agent skill

The crate also ships an [Agent Skill](https://agentskills.io) that points coding agents at the guides for your installed version and lists the rules they most often get wrong. Install it into your application with:

```shell
npx skills add sanlilab/laravel-rust-auth --skill laravel-passkeys
```

## License

MIT
