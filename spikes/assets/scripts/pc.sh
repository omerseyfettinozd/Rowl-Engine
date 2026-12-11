#!/usr/bin/env bash
# PC: build the test set, then benchmark on Vulkan and GL.
# Run from anywhere: spikes/assets/scripts/pc.sh
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --bin assets-prep --bin assets-bench
./target/release/assets-prep
mkdir -p results
RT_BACKEND=vulkan ./target/release/assets-bench
RT_BACKEND=gl ./target/release/assets-bench || echo "GL koşusu başarısız (yukarıdaki iletiye bakın)"
ls -la results/
