#!/usr/bin/env bash
# PC measurement: build slice-audio-bench, run it against a game dir,
# save the raw stdout, stderr and the AUDIO_REPORT JSON under results/.
# Usage: scripts/audio-pc.sh [game-dir]        (default: game)
# Env: EXTRA="--music-a assets/audio/a.ogg" extra args for the bench.
set -euo pipefail
cd "$(dirname "$0")/.."
ASSETS="${1:-${GAME_DIR:-game}}"
mkdir -p results
cargo build --release --offline -p slice-audio --bin slice-audio-bench
set +e
# shellcheck disable=SC2086
./target/release/slice-audio-bench --assets "$ASSETS" ${EXTRA:-} > results/audio-pc.txt 2> results/audio-pc-stderr.log
CODE=$?
set -e
cat results/audio-pc-stderr.log || true
grep '^AUDIO_REPORT ' results/audio-pc.txt | sed 's/^AUDIO_REPORT //' > results/audio-pc.json || true
ls -la results/audio-pc.txt results/audio-pc-stderr.log results/audio-pc.json || true
if [ "$CODE" -eq 0 ] && [ ! -s results/audio-pc.json ]; then
  echo "HATA: AUDIO_REPORT bulunamadı" >&2
  exit 1
fi
exit "$CODE"
