#!/bin/sh
# All checks that must pass before a change is accepted. Runs inside the dev container.
set -eu
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
cargo build --workspace --release
