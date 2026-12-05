#!/usr/bin/env bash
# K24 masaüstü derleme: Rust cdylib + .NET Desktop
set -euo pipefail
cd "$(dirname "$0")/../.."

echo "=== Rust cdylib (linux-x64) ==="
cargo build --release

echo "=== .NET Desktop build ==="
dotnet build host/Desktop -c Release

echo "=== Çıktılar ==="
ls -la target/release/librowl_embed.so
ls -la host/Desktop/bin/Release/net10.0/k24-embed
