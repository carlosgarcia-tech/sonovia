#!/usr/bin/env bash
# Quality gate for Sonovia.
#
# Rust does not use ESLint: the compiler checks syntax and types, Clippy is the
# linter, and rustfmt enforces formatting. This script runs all of them plus the
# test suite, so a failure here is a real code failure and not an editor
# artifact.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

echo "==> cargo fmt"
cargo fmt --all -- --check

echo "==> cargo check"
cargo check --workspace --all-targets --all-features

echo "==> cargo clippy"
cargo clippy --workspace --all-targets --all-features -- -D warnings

echo "==> cargo test"
cargo test --workspace --all-features

echo "OK: formato, compilación, Clippy y pruebas"
