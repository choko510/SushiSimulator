#!/bin/sh
# 組み立てて、通ったときだけ撮影する（古い exe で撮らないため）。使い方: tools/shots.sh [視点,視点]
cd "$(dirname "$0")/.." || exit 1
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-6}"
cargo build --release -p game && rm -f shots/work/*.png && ./target/release/game.exe --shots $1 && ls -la shots/work
