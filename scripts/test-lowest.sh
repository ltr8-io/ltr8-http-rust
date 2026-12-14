#!/usr/bin/env bash
#
# Runs the tests on the oldest dependency that Cargo.toml admits. The library has none, so the one
# is serde_json, which reads the suite for the tests. Cargo.lock holds the newest that builds on
# Rust 1.85.
#
# It puts Cargo.lock back as it was.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

LOCK="$(mktemp)"
cp Cargo.lock "$LOCK"
trap 'cp "$LOCK" Cargo.lock; rm -f "$LOCK"' EXIT

cargo update --quiet serde_json --precise 1.0.30
cargo tree --locked --edges normal

cargo test --locked
