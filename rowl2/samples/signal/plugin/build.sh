#!/usr/bin/env bash
# Makes the plugin of the sample mod: ./build.sh [file.wasm]
# Rust and `rustup target add wasm32-unknown-unknown` are all it needs.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$(realpath -m "${1:-$here/../mod/assets/plugins/morse.wasm}")
mkdir -p "$(dirname "$out")"
cd "$here"
rustc --edition 2024 --crate-type cdylib --target wasm32-unknown-unknown -D warnings \
  -C opt-level=s -C panic=abort -C strip=symbols -C link-arg=-zstack-size=65536 morse.rs -o "$out"
