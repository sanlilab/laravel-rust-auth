#!/bin/sh
# Every gate a change must pass. Run from the workspace root:
#   sh .agents/skills/rust-crate-packaging/scripts/check.sh
set -eu

msrv=$(sed -n 's/^rust-version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -1)
[ -n "$msrv" ] || { echo "rust-version is missing from the workspace Cargo.toml"; exit 1; }

step() {
    echo
    echo "== $*"
    "$@"
}

step cargo fmt --all --check
step cargo clippy --workspace --all-targets --all-features -- -D warnings
step cargo test --workspace --all-features
(
    export RUSTDOCFLAGS="-D warnings"
    step cargo doc --workspace --no-deps --all-features
)
step cargo "+$msrv" test --workspace --all-features

# Workspace builds unify features, which hides a crate leaning on a feature only a sibling enabled.
packages=$(cargo metadata --no-deps --format-version 1 |
    python3 -c 'import json, sys; print(" ".join(p["name"] for p in json.load(sys.stdin)["packages"]))')
for package in $packages; do
    step cargo check --quiet --package "$package" --all-targets
done

if cargo hack --version >/dev/null 2>&1; then
    # A workspace whose crates cannot build without one of several features lists the
    # combinations to skip in .cargo/hack-flags, one line of cargo-hack flags.
    hack_flags=""
    [ -f .cargo/hack-flags ] && hack_flags=$(cat .cargo/hack-flags)
    # shellcheck disable=SC2086
    step cargo hack check --workspace --each-feature --no-dev-deps $hack_flags
fi
if [ -f deny.toml ] && cargo deny --version >/dev/null 2>&1; then
    step cargo deny check
fi

echo
echo "all gates passed (MSRV $msrv)"
