---
name: rust-senior-review
description: "The final review pass a senior Rust engineer gives a change before it ships. Use before reporting any Rust work as done, before committing a finished crate or feature, when asked to review or clean up Rust code, and whenever code was ported from PHP, TypeScript or another language. Finds what compilers and lints miss: code shaped like another language, needless abstraction, clone-driven ownership, leaked secrets, weak tests and public API that should be private."
---

# Senior review pass

Passing gates mean the code is acceptable to the compiler. This pass makes it acceptable to the maintainer who supports the API for years and to the user who has never seen the source. Read your own diff as both of them.

## 1. Gates first

```sh
sh .agents/skills/rust-crate-packaging/scripts/check.sh
```

Do not start the review on a red tree.

## 2. Read the crate as a user

Run `cargo doc --no-deps --open`, or read the generated item list, without looking at the source.

- Can you send the first message, or protect the first route, from the README alone?
- Does every item on the page deserve to be public? Whatever you cannot explain to a user becomes `pub(crate)`.
- Does any signature show a type from a wrapped crate?
- Does each summary line say what the item is for, and each fallible function say when it fails?

## 3. Hunt the smells

Search for each one. Fix it or write down why it stays.

**Shaped like another language.** These packages are ports. Port the behavior, not the class diagram.
- A trait per struct, or a trait with one implementation that only tests use.
- Getters and setters for every field, `get_` prefixes, a `new()` that performs I/O.
- Types named `Manager`, `Service`, `Helper`, `Handler`, `Util`. Modules named `utils`, `helpers`, `common`.
- Sentinel values or `Option` standing in for an enum. Strings standing in for states.
- Inheritance rebuilt with `Deref` or with layered wrapper structs.

**Ownership by trial and error.**
- `.clone()` added until the borrow checker went quiet. Borrow instead, or move the value once.
- `Arc<Mutex<T>>` or `Rc<RefCell<T>>` used as the default way to share.
- `'static` bounds, extra lifetimes or `Box<dyn ...>` added to silence an error and not needed afterward.
- Parameters typed `&String`, `&Vec<T>` or an owned `String` that is only read.
- `collect()` into a `Vec` that is iterated once.

**Abstraction without a second user.**
- A generic parameter instantiated with one type. A trait object where an enum fits. A builder for two fields. A module holding one small item. A function called from one place that hides more than it names.

**Failure handled loosely.**
- `unwrap`, `expect`, indexing `[i]`, slicing or integer `as` casts on anything that came from outside.
- `map_err(|_| ...)`, `.ok()` or `let _ =` discarding an error someone will want when debugging.
- An error variant the caller cannot act on, or two failures the caller must tell apart folded into one.
- A retry around a call that is not idempotent, or an outbound call without a deadline.

**Secrets.**
- `#[derive(Debug)]` on a type holding a token, key, secret or password.
- A secret inside an error message, log line or span field. A provider URL with the token in its path counts.
- Secrets compared with `==`. Use a constant-time comparison.
- Plaintext of something that should be stored as a hash.

**Async.** Walk the ten rules in `rust-async-library` against every `async fn` in the diff.

**Tests.**
- A test that still passes when the behavior is broken. Flip the condition in your head and see whether it fails.
- A test that repeats the implementation, asserts a constant, or checks only the happy path.
- A missing test for any error variant or rejected input.

**Residue.**
- Comments that narrate the code, commented-out code, `TODO` without an owner.
- `#[allow]`, or an `#[expect]` whose reason is not a reason.
- Dependencies or features nothing uses. A dependency std or the framework replaces (`rust-modern`).
- Functions longer than a screen, nesting deeper than three levels, files that do two jobs.

## 4. Check it against the framework

Open the nearest equivalent inside `laravel-rust`, such as its Slack channel or its session guard, and compare naming, builder style, configuration, error mapping and test style. Where the package differs without a reason, make it match. A package feels first-party when a reader cannot tell where the framework stops.

## 5. Report

End with what you changed in this pass and what you left with a reason. "Reviewed, no changes" is acceptable only alongside the list of what you searched for.
