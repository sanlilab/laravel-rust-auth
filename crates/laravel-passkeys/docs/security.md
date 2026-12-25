# Security Notes

- [Introduction](#introduction)
- [What the server stores](#what-the-server-stores)
- [What a login checks](#what-a-login-checks)
- [Ceremonies](#ceremonies)
    - [More than one server](#more-than-one-server)
- [The signature counter](#the-signature-counter)
- [Rate limits](#rate-limits)
- [What the crate doesn't do](#what-the-crate-doesnt-do)

<a name="introduction"></a>
## Introduction

This page says plainly what the crate protects against, what it stores, what it limits, and where your application has to do its part. Most of the protection comes from WebAuthn itself: the private key never leaves the user's authenticator, and a browser signs only for the domain the passkey belongs to, so a phishing site can't collect a signature for yours.

<a name="what-the-server-stores"></a>
## What the server stores

Nothing secret. The `passkeys` table holds each passkey's public key, inside the `webauthn-rs` credential JSON, the SHA-256 of its credential ID, the random user handle, its name, and its counter and timestamps. A copy of the table lets nobody log in, because signing a login needs the private key, which stays on the authenticator. So nothing is encrypted or hashed for secrecy: the credential ID is hashed only so it fits a unique index.

The table still needs protecting from writes. Anyone who can insert a row can add a passkey of their own to any account.

The user handle is a random UUID, not the user's key. The authenticator stores it with the passkey and returns it at each login, and it reveals nothing about the account.

<a name="what-a-login-checks"></a>
## What a login checks

A login succeeds only when all of these hold:

- The answer belongs to the latest ceremony this session started, in the last five minutes, and hasn't used it.
- The passkey is registered, for the user type `verify_login` was called with, under the user handle the authenticator returned.
- `webauthn-rs` verifies the signature with the stored public key, over the session's challenge, from the configured origin, for the configured relying party ID.
- The authenticator verified the user, with their biometric or PIN. Registration requires the same.
- `find_for_passkey` returns the owner.
- The [signature counter](#the-signature-counter) rose, for an authenticator that keeps one.

Logging the user in with `auth.login` regenerates the session ID, so a session ID planted before the login can't ride on it. Serve the routes in your `web` group, so the framework's CSRF protection covers them.

These checks live in the crate's functions, not in its handlers, so they hold whichever handler calls `verify_login` and `register`. What happens after a verified login is your handler's.

<a name="ceremonies"></a>
## Ceremonies

A ceremony is one registration or one login, from the request for options to the browser's answer. Its state, including the challenge the authenticator must sign, waits in the cache under a random 40-character ID, and the session holds only that ID.

The state stays out of the session on purpose. With the framework's default `cookie` session driver, the session lives in the browser, and every copy of an old cookie still holds what it held. A challenge kept there could be answered again with an old cookie. A cache entry can be taken once. When an answer arrives, the crate takes the entry out of the cache, and when two requests send the same session at once, only the one whose removal succeeded goes on. So:

- Each ceremony works once. An answer that gets as far as verification uses it up, even when it fails.
- A ceremony expires after five minutes, the browser's default timeout.
- A session holds at most one ceremony of each kind: one login and one registration. Asking for options again deletes the session's earlier ceremony, so its challenge can't be answered anymore. Two requests for options that send the same session at once, or a request that sends an old copy of a `cookie` session, can leave an earlier ceremony behind until it expires.
- A registration works only for the user who asked for its options. Another user who gets hold of the session gets `PasskeyError::NoCeremony`.

<a name="more-than-one-server"></a>
### More than one server

The options and the answer are two requests, and they may reach different servers or processes. The cache must be one they share: set `CACHE_STORE=database` or `CACHE_STORE=redis`. With the `memory` store, the default when `CACHE_STORE` isn't set, an answer that reaches another process than its options fails with `NoCeremony`. With the `discard` store, every answer fails that way, and passkeys can't work at all. The login rate limits have the same need: with the `memory` store, each process counts on its own.

<a name="the-signature-counter"></a>
## The signature counter

Some authenticators, mostly hardware security keys, keep a counter that rises with every signature, and report it with each login. The crate records the highest counter it has seen for each passkey, and rejects a login whose counter isn't above it.

What it catches: someone who copied the authenticator's private key, if that's possible for the authenticator, and uses the copy. Once both the copy and the original have logged in, one of them reports a counter that isn't above the other's, and that login fails with `PasskeyError::Rejected`.

What it doesn't catch:

- Synced passkeys, such as those in iCloud Keychain or Google Password Manager. They report a counter of `0` on every login, and the check doesn't apply to them. A passkey that once reported a counter above `0` and later reports `0` is rejected.
- A copy used before the original logs in again. The copy's logins succeed, and the next login of the original is the one rejected.
- A copy used while the original is never used again.

The crate only rejects the login. It doesn't delete or lock the passkey, and it doesn't tell the user. If you need that, watch for `PasskeyError::Rejected` from `verify_login` in your logs.

Two logins with the same security key that race each other, such as from two browser tabs, can see one rejected, when the later signature reaches the server first. Trying again works.

<a name="rate-limits"></a>
## Rate limits

A login is open to anyone, so both login functions count the client's requests, per IPv4 address or IPv6 `/64` network, before they do any work. The counting lives in the functions, so it holds whichever handler calls them:

| Function | Limit | Default | Counts |
| --- | --- | --- | --- |
| `login_options` | `PASSKEYS_LOGIN_OPTIONS_PER_MINUTE` | `30` | Every call. Nothing starts the count over |
| `verify_login` | `PASSKEYS_ATTEMPTS_PER_MINUTE` | `10` | Every call. A successful login starts the count over |

- The framework counts with a token bucket: a client with a limit of ten can send ten requests at once, and then one more every six seconds.
- A request over the limit gets a `429 Too Many Requests` with a `Retry-After` header and the framework's `TooManyAttempts` error. It stores no ceremony and verifies nothing. The functions `login_options` and `verify_login` count, so the limits hold whichever handler calls them. A login body that fails validation never reaches `verify_login`, so it isn't counted, and costs no more than any other invalid form.
- The address is the one `request.ip_network()` returns: an IPv4 address, or the `/64` network of an IPv6 address, since one IPv6 client usually holds a whole `/64`. Behind a load balancer or a proxy, configure the framework's trusted proxies, as its `middleware.md` guide describes, or every client shares the proxy's address and one limit.

The options limit bounds the cache. Each request for options stores a ceremony for five minutes, so with the default one address or network can have at most about 180 ceremonies waiting: 30 at once, and then 30 a minute. A session keeps only its latest ceremony, as [Ceremonies](#ceremonies) explains, so only requests that start new sessions add to the count. A client with addresses in many networks gets a limit for each. To cap passkey logins across all clients, give your login routes a global `Throttle`, as [Managing Passkeys](managing.md#middleware-for-your-routes) shows. The options limit is the higher one because every login starts with options, and a login page that offers passkeys in its autofill asks for options on every visit. Its count doesn't start over after a successful login, because a client with one working passkey could then store ceremonies without end.

Guessing isn't what the login limit stops: a signature can't be guessed. It keeps one client from making the server verify signatures and query the database without end. A successful login starts the client's count over, as a correct two-factor code does, so people who share an address, such as an office network, don't use up each other's attempts by logging in. A client with a working passkey can start its own count over the same way, but that only lets it fail more often: it still can't guess a signature.

The functions that manage passkeys take a user, so the routes that serve them need a logged-in user, and have no limit of their own. Give those routes `Authenticate` and any limit they need. The crate's management handlers refuse a guest even without `Authenticate`, because they take the user from the framework's `Authenticated`.

<a name="what-the-crate-doesnt-do"></a>
## What the crate doesn't do

- It registers no routes and knows no URLs. Your application serves every route, and its browser code picks where to go after a login.
- It doesn't ask for the password before a passkey is registered or deleted. Add a password confirmation to those routes, as [Registering Passkeys](registering.md#asking-for-the-password-first) shows.
- It doesn't recover accounts. A user who loses every device with their passkeys needs another way in, such as their password or a password reset.
- It doesn't remove a deleted passkey from the user's device, and it doesn't notify the user when a passkey is added or deleted.
- It doesn't check attestation, so it accepts any authenticator, and can't tell which make or model it is.
