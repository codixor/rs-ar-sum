#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=1
seconds=${FUZZ_SECONDS:-30}
[[ "$seconds" =~ ^[1-9][0-9]{0,3}$ ]] || { echo "FUZZ_SECONDS must be 1..9999" >&2; exit 2; }
cargo metadata --locked --manifest-path fuzz/Cargo.toml --format-version 1 >/dev/null
lock=$(sha256sum fuzz/Cargo.lock)
# Prebuilt cargo-fuzz can target musl even when rustc and ASan use glibc.
nightly=${NIGHTLY:-nightly}
host=$(rustc "+$nightly" -vV | sed -n 's/^host: //p')
test -n "$host"
for name in spans ranking; do
  # libFuzzer writes discoveries to the first corpus. Tracked seeds stay immutable.
  mkdir -p "fuzz/corpus/$name"
  cargo "+$nightly" fuzz run --target "$host" --dev --sanitizer address "$name" "fuzz/corpus/$name" "fuzz/seeds/$name" -- \
    -max_total_time="$seconds" -max_len=2048 -timeout=20 -rss_limit_mb=384 \
    -print_final_stats=1 -verbosity=0
done
[[ "$(sha256sum fuzz/Cargo.lock)" == "$lock" ]]
