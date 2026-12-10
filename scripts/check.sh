#!/usr/bin/env bash
# Standard checks: fmt, clippy (all features, -D warnings) and tests. CI runs this same script.
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n==> %s\n' "$*"; }

step "cargo fmt --check"
cargo fmt --all -- --check

step "cargo clippy (all features, -D warnings)"
cargo clippy --all-targets --all-features -- -D warnings

step "cargo test (all features)"
cargo test --all-features
