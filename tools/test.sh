#!/bin/sh
# clippy と全部のテスト。使い方: tools/test.sh
cd "$(dirname "$0")/.." || exit 1
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-6}"
cargo clippy --release --workspace --all-targets -- -D warnings && cargo test --release --workspace
