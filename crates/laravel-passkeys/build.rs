//! Rebuilds the crate when a migration is added, so `migrations!` embeds it.

fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
}
