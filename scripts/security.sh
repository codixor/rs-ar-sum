#!/usr/bin/env bash
# Run from any directory on a supported Linux host. No credentials required.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
export RUSTDOCFLAGS="-D warnings"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
case "$CARGO_TARGET_DIR" in /*) ;; *) export CARGO_TARGET_DIR="$PWD/$CARGO_TARGET_DIR";; esac
rustc -Vv
cargo deny --version
cargo audit --version
cargo "+${NIGHTLY:-nightly}" fuzz --version
cargo fmt --all -- --check
cargo fmt --manifest-path fuzz/Cargo.toml --all -- --check
builder=tools/stopwords/Cargo.toml
cargo fmt --manifest-path "$builder" --all -- --check
cargo clippy --manifest-path "$builder" --locked --all-targets -- -D warnings
cargo test --manifest-path "$builder" --locked
cargo run --manifest-path "$builder" --locked -- check
cargo check --locked --all-targets --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
# Print the Linux memory measurement even on success.
cargo test --locked --all-features --test split_memory -- --nocapture
cargo test --locked --examples
cargo doc --locked --no-deps --all-features
cargo run --locked --example evaluate -- tests/coverage.tsv
cargo package --locked --allow-dirty
for dir in . fuzz tools/stopwords; do
  (
    cd "$dir"
    cargo deny --config "$OLDPWD/deny.toml" --locked --all-features check
    cargo audit --file Cargo.lock --deny warnings
  )
done
cargo check --manifest-path fuzz/Cargo.toml --locked --all-targets
cargo clippy --manifest-path fuzz/Cargo.toml --locked --all-targets -- -D warnings
bash scripts/fuzz.sh
