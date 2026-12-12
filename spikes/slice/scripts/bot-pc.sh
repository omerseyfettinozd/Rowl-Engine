#!/usr/bin/env bash
# Headless slice bot on PC. Usage: scripts/bot-pc.sh
set -euo pipefail
cd "$(dirname "$0")/.."
if [ ! -f game/assets/images/meadow.jpg ]; then
  scripts/fetch-assets.sh
fi
mkdir -p results
cargo run --offline --release -p slice-bot -- --game game --out results/d1-bot-pc.json
echo "sonuç: results/d1-bot-pc.json"
echo "telemetri: results/telemetry.jsonl"
