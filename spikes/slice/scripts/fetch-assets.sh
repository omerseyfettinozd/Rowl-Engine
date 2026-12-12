#!/usr/bin/env bash
# Copies the sample images/audio into game/assets (gitignored).
# Run from anywhere: scripts/fetch-assets.sh
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
SLICE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_ROOT="$(cd "$SLICE_DIR/../.." && pwd)"
DEST="$SLICE_DIR/game/assets"
mkdir -p "$DEST/images" "$DEST/audio"
cp "$REPO_ROOT/samples/first_light/Assets/images/meadow.jpg" "$DEST/images/meadow.jpg"
cp "$REPO_ROOT/samples/first_light/Assets/images/margot.jpg" "$DEST/images/margot.jpg"
cp "$REPO_ROOT/spikes/audio/assets/music_a.ogg" "$DEST/audio/music_a.ogg"
cp "$REPO_ROOT/spikes/audio/assets/sfx_0.ogg" "$DEST/audio/sfx_0.ogg"
mkdir -p "$DEST/fonts"
cp "$REPO_ROOT/samples/first_light/Assets/fonts/default.ttf" "$DEST/fonts/default.ttf"
echo "varlıklar kopyalandı: $DEST"
ls -l "$DEST/images" "$DEST/audio"
