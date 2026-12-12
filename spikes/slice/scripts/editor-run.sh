#!/usr/bin/env bash
# M3 editör koşumu: slice-ffi derle, Avalonia editörünü derle, selftest çalıştır.
# Kullanım: scripts/editor-run.sh [game-dir]   (varsayılan: game)
set -euo pipefail
cd "$(dirname "$0")/.."   # spikes/slice
export MSBuildEnableWorkloadResolver=false
GAME="${1:-game}"
cargo build --offline -p slice-ffi --release
dotnet build -c Release editor/SliceEditor.csproj
export SLICE_FFI_LIB="$PWD/target/release/libslice_ffi.so"
dotnet "$PWD/editor/bin/Release/net10.0/SliceEditor.dll" --game "$GAME" --selftest
