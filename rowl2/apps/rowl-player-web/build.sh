#!/usr/bin/env bash
# Makes the web player: build.sh <folder>. Needs what `env.sh` says, and wasm-bindgen of the version
# in Cargo.toml (WASM_BINDGEN).
set -euo pipefail
out=$(realpath -m "${1:?usage: build.sh <folder>}")
cd "$(dirname "$0")"
source ./env.sh
bindgen=${WASM_BINDGEN:-wasm-bindgen}
profile=${PROFILE:-web}
target=wasm32-unknown-unknown
cargo build --locked --profile "$profile" --target "$target" -p rowl-player-web
made=$(cargo metadata --locked --no-deps --format-version 1 | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')
mkdir -p "$out"
rm -rf "$out/snippets"
"$bindgen" --target web --no-typescript --out-name player --out-dir "$out" \
  "$made/$target/$profile/rowl_player_web.wasm"
mv "$out/player_bg.wasm" "$out/player.wasm"
sed -i 's/player_bg\.wasm/player.wasm/g; /^import /s#"wasi_snapshot_preview1"#"./wasi.js"#' "$out/player.js"
cp site/* "$out/"
