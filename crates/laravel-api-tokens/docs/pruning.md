# Pruning Expired Tokens

- [Introduction](#introduction)
- [Running the command](#running-the-command)
- [Scheduling it](#scheduling-it)

<a name="introduction"></a>
## Introduction

An expired token stops authenticating the moment its `expires_at` passes, but its row stays in the `personal_access_tokens` table, so the user can still see it on their settings page. Nothing deletes it on its own. The `api-tokens:prune-expired` command deletes the tokens that expired a while ago, and you schedule it to keep the table small.

Revoked tokens need no pruning: revoking deletes the row right away. Tokens that never expire are never pruned.

<a name="running-the-command"></a>
## Running the command

`ApiTokensServiceProvider` registers the command. It deletes every token whose `expires_at` is more than 24 hours in the past:

```shell
laravel api-tokens:prune-expired
```

`--hours` changes the 24 hours. `--hours=0` deletes every token that has expired:

```shell
laravel api-tokens:prune-expired --hours=72
```

The command deletes tokens of every user type at once, and prints `Tokens expired for more than 72 hours pruned successfully.` when it's done.

<a name="scheduling-it"></a>
## Scheduling it

Schedule the command in your application's schedule, as the framework's `scheduling.md` guide describes:

```rust
use laravel::config::Config;
use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, _config: &Config) {
    schedule.command("api-tokens:prune-expired --hours=24").daily();
}
```
