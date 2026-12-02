---
name: laravel-api-tokens
description: Issues, checks, and revokes personal access tokens in a Laravel for Rust application with the laravel-api-tokens crate (hashed, scoped, expiring tokens, like Sanctum). Use when implementing `HasApiTokens`, registering an `ApiTokens<User>` guard, creating or revoking tokens, protecting routes with `Authenticate::via` or `Abilities`, setting the `API_TOKENS_*` variables, pruning expired tokens, or testing token-protected routes.
---

# API tokens with laravel-api-tokens

## Read the installed guides first

The crate ships Markdown guides for the exact version in the application's `Cargo.lock`. From the application's root, print their directory with this skill's script, then read the guide for your task before writing code. Never guess this crate's API from Sanctum.

```sh
sh .agents/skills/laravel-api-tokens/scripts/docs-path.sh
```

Adjust the path if the skill is installed elsewhere, such as `.claude/skills/`. `<docs>/documentation.md` lists every guide.

| Task | Guide |
| --- | --- |
| Install, `HasApiTokens`, the guard per user type, the table, `API_TOKENS_*` | `installation.md` |
| `create_token`, the plain text, what is stored, expiry, listing, revoking | `tokens.md` |
| `Authenticate::via`, when a token authenticates, several user types, throttling | `authentication.md` |
| `Abilities`, `AccessToken::current()`, session requests, `ApiTokenError` | `abilities.md` |
| `api-tokens:prune-expired` and its schedule | `pruning.md` |
| Tests | `testing.md` |

Authentication itself is the framework's: read its `authentication.md` (Stateless authentication) and `testing.md`, which the `writing-laravel-rust-apps` skill locates.

## Rules

- Register `ApiTokensServiceProvider` once, and `app.instance(ApiTokens::<U>::new())` in `with_services` for every user type that owns tokens. The provider registers no guard, and a route behind `Authenticate::via::<ApiTokens<U>>()` fails with a server error until the guard is registered.
- Give every user type its own `TOKENABLE_TYPE`, and never change it once tokens exist. Two types with the same name let a token of one authenticate the other type's user with the same key.
- The plain text exists only in the `NewAccessToken` that `create_token` returns. Put `plain_text.as_str()` in the response that created the token, once. Never log it, store it in a column, the session, or a flash message, put it in a URL, or format it into an error.
- Put token routes in `src/routes/api.rs` behind `Authenticate::via::<ApiTokens<User>>()`, with `Abilities` after it. `Abilities` answers `401` to a request the session authenticated, unlike Sanctum, so never put it on routes your own frontend calls with the session.
- Abilities only narrow a token. Still authorize the user with the framework's policies or gates.
- Revoke a key that came from a request with `user.revoke_token(id)`, which answers `404` for another user's token. Never delete a `PersonalAccessToken` found by a raw ID from the request.
- Keep users out, such as suspended accounts, by returning `None` from `find_for_api_token`.
- Schedule `api-tokens:prune-expired`: expired tokens stay in the table until it runs.
- The crate doesn't rate limit token requests. Add `Throttle` after `Authenticate::via`.
- In tests, create a real token and send it with `.token(token.plain_text.as_str())`. `acting_as` skips the guard, so every route behind `Abilities` answers `401` to it.
