# Changelog

Notable changes to `laravel-passkeys`. A `0.y.z` release bumps `y` for a breaking change and `z` otherwise.

## 0.6.0 (2026-12-25)

### Breaking

- Requires `laravel-rust` 0.5. An application on `laravel-rust` 0.4 stays on `laravel-passkeys` 0.5.

### Changed

- `login_options` and `verify_login` count an IPv6 client by its `/64` network, through the framework's new `request.ip_network()`, as the framework's own limits now do. One client usually holds a whole `/64`, and could change its address to get a new limit. IPv4 clients are still counted per address.

No public item, migration, route or variable changes.

## 0.5.0 (2026-12-25)

### Breaking

- Requires `laravel-rust` 0.4. An application on `laravel-rust` 0.3 stays on `laravel-passkeys` 0.4.

No public item, migration, route or variable changes.

## 0.4.0 (2026-12-14)

### Breaking

- Requires `laravel-rust` 0.3. An application on `laravel-rust` 0.2 stays on `laravel-passkeys` 0.3.

### Changed

- A request without a valid CSRF token gets `403` with an `X-CSRF-Error: token-mismatch` header, where `laravel-rust` 0.2 answered `419`. A client that checked for `419` reads that header instead.

No public item, migration, route or variable changes.

## 0.3.0 (2026-12-06)

### Breaking

- Requires `laravel-rust` 0.2. An application on `laravel-rust` 0.1 stays on `laravel-passkeys` 0.2.

No public item, migration, route or variable changes.

## 0.2.0 (2026-12-03)

The crate is a library the application wires itself: it registers no routes and knows no URLs.

### Breaking

- `PasskeyRoutes` and `PendingPasskeyRoutes` are gone, with the `/passkeys/...` routes they registered. Serve the handlers in `handlers` at paths of your own, with `Authenticate` around the four that manage passkeys, or write your own handlers around the functions below.
- `PASSKEYS_REDIRECT` and `PASSKEYS_TWO_FACTOR_REDIRECT`, and the `redirect` and `two_factor_redirect` fields of `PasskeysConfig`, are gone. `LoginResponse` is `{ "two_factor": bool }`: the browser code that made the request picks where to go. `LoginResponse::logged_in()` and `LoginResponse::two_factor_challenge()` build it for a handler of your own.
- The `two-factor` feature, `passkeys_with_two_factor` and `handlers::login_with_two_factor` are gone, and the crate no longer depends on `laravel-two-factor`. A login handler of your own composes the two crates with `verify_login`, as the two-factor guide shows.
- `@sanlilab/laravel-passkeys` 0.2.0 has no `prefix` and no default URL. Each helper takes one object with the URLs it calls, `registerPasskey({ optionsUrl, url, name })` and `loginWithPasskey({ optionsUrl, url, ... })`, and `loginWithPasskey` resolves to `{ two_factor }`. The shared options type `PasskeyOptions` is now `PasskeyRequestOptions`, and `registerPasskey` takes `RegisterOptions`.

```rust,ignore
// 0.1
route.passkeys::<User>().login_middleware(Throttle::per_minute(10));

// 0.2: the paths are yours
route.middleware(Authenticate).group(|route| {
    route.post("/user/passkeys/options", handlers::options::<User>);
    route.post("/user/passkeys", handlers::store::<User>);
    route.get("/user/passkeys", handlers::index::<User>);
    route.delete("/user/passkeys/{passkey}", handlers::destroy::<User>);
});
route.middleware(Throttle::per_minute(10)).group(|route| {
    route.post("/login/passkey/options", handlers::login_options);
    route.post("/login/passkey", handlers::login::<User>);
});
```

```ts
// 0.1
await registerPasskey("MacBook");
const { redirect } = await loginWithPasskey({ remember: true });
window.location.assign(redirect);

// 0.2
await registerPasskey({ optionsUrl: "/user/passkeys/options", url: "/user/passkeys", name: "MacBook" });
const { two_factor } = await loginWithPasskey({ optionsUrl: "/login/passkey/options", url: "/login/passkey", remember: true });
window.location.assign(two_factor ? "/two-factor-challenge" : "/dashboard");
```

### Added

- The ceremonies are public functions, which an application calls from handlers of its own: `registration_options(&user, &session)` and `register(&user, &session, name, &credential)` register a passkey, and `login_options(&session, &request)` and `verify_login::<U>(&session, &request, &credential)` verify a login and return the passkey's owner without logging them in. The single-use ceremony, the one pending ceremony per session, both login rate limits, the user handle check and the signature counter live in these functions, so they hold whichever handler calls them.
- `RegistrationCredential` and `LoginCredential` are the browser's answers. They deserialize from the JSON that `PublicKeyCredential.toJSON()` returns, and work as fields of a `#[laravel::input]` struct, so `Valid<T>`, `ValidRequest<T>` and `Json<T>` read them with the application's other fields.

- The guides document the JSON the functions and handlers take and return, independent of any client, and show the browser's own `parseCreationOptionsFromJSON`, `parseRequestOptionsFromJSON` and `toJSON()`. The browser package is optional.

### Changed

- The handlers in `handlers` are thin wrappers over those functions, and the management handlers refuse a guest even on a route without `Authenticate`. A login or registration body without a valid `credential` now fails validation on `credential` or its fields, instead of with `the request body is invalid`, and a login body that fails validation no longer counts against `PASSKEYS_ATTEMPTS_PER_MINUTE`.

## 0.1.0 (2026-12-03)

The first release.

- `PasskeyRoutes::passkeys` registers six routes for registering, listing, deleting and logging in with discoverable passkeys, and lets the application give middleware to every route, to the four that manage passkeys, or to the two login routes. The handlers live in `handlers`, and `passkeys(&user)` and `delete(&user, id)` back a settings page of the application's own.
- The options handlers return `RegistrationOptions` and `LoginOptions`, which serialize as WebAuthn's JSON and keep `webauthn-rs` types out of the public API.
- A ceremony's state waits in the cache under a random ID that the session holds, and works once, even when a client sends the same session cookie again. Asking for options again replaces the session's earlier ceremony, so a session holds at most one login and one registration. A registration belongs to the user who asked for its options.
- A login whose signature counter isn't above the last one seen is rejected, for authenticators that keep a counter. Both login routes are rate limited per client before they do any work: requests for login options by `PASSKEYS_LOGIN_OPTIONS_PER_MINUTE`, so a client can't fill the cache with ceremonies, and login attempts by `PASSKEYS_ATTEMPTS_PER_MINUTE`, whose count a successful login starts over.
- Each user type names itself with `PASSKEY_TYPE`, which has no default, and a passkey logs in only users of its type and user handle.
- The `two-factor` feature, off by default, adds `passkeys_with_two_factor`, whose login sends users with `laravel-two-factor` enabled to its challenge.
- `PasskeysServiceProvider` registers the `PASSKEYS_*` configuration, the `passkeys` migration and the relying party, and stops the boot when the settings can't work.
- The `js/` folder holds `@sanlilab/laravel-passkeys`, browser helpers for registering a passkey and logging in with one.
- Guides in `docs/`, shipped in the crate so they match the installed version: installation and configuration, registering passkeys, logging in, managing passkeys, the browser package, passkeys and two-factor authentication, security notes, and testing. Their Rust examples compile as doctests.
- An Agent Skill in `skills/laravel-passkeys/`, also shipped in the crate, that points coding agents at the installed guides with `scripts/docs-path.sh`. Install it with `npx skills add sanlilab/laravel-rust-auth --skill laravel-passkeys`.
