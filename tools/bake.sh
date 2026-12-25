#!/bin/sh
# 映り込みの絵（assets/env/）を撮り直す。店の形、素材、灯りを変えたら使う。使い方: tools/bake.sh
cd "$(dirname "$0")/.." || exit 1
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-6}"
cargo build --release -p game || exit 1
# 光は壁や天井ではね返るので、撮った絵を使って3回撮る
for i in 1 2 3; do
    ./target/release/game.exe --bake > target/bake.txt 2>&1 || { cat target/bake.txt; exit 1; }
    echo "bake $i"
done
