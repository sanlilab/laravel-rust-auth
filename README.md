# laravel-rust-auth

Community authentication packages for [Laravel for Rust](https://github.com/laravel/rust-framework):

- `laravel-two-factor`: TOTP two-factor authentication with recovery codes
- `laravel-passkeys`: passwordless login with passkeys (WebAuthn)
- `laravel-api-tokens`: hashed, scoped, expiring API tokens

Work in progress.

## Running the tests

```shell
cargo test --workspace --all-features
```

The tests use an in-memory SQLite database. To run them against PostgreSQL or MySQL, name a database
in `TEST_DATABASE_URL`. Each test borrows a numbered copy of it, such as `auth_tests_unit_1`, so the
user needs permission to create databases:

```shell
TEST_DATABASE_URL=postgres://postgres@127.0.0.1/auth_tests cargo test --workspace --all-features
TEST_DATABASE_URL=mysql://root@127.0.0.1/auth_tests cargo test --workspace --all-features
```
