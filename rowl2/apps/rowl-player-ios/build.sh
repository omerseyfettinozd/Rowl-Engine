#!/usr/bin/env bash
# Makes the player for iPhones and iPads that games are made of. Only on a Mac with Xcode:
#   apps/rowl-player-ios/build.sh <folder>/ios
set -euo pipefail
if [ "$(uname -s)" != Darwin ] || ! xcrun --sdk iphoneos --show-sdk-path > /dev/null 2>&1; then
  echo "a player for iOS can only be made on a Mac with Xcode; nothing was made" >&2
  exit 2
fi
sdk=$(xcrun --sdk iphoneos --show-sdk-version)
if [ "${sdk%%.*}" -ge 27 ]; then
  # Such a program ends at once unless it knows scenes, and winit does not yet (TN3187).
  echo "take Xcode 26: a game made with the SDK of iOS $sdk would not start" >&2
  exit 2
fi
mkdir -p "$1"
folder=$(cd "$1" && pwd)
cd "$(dirname "$0")/../.."
rustup target add aarch64-apple-ios
IPHONEOS_DEPLOYMENT_TARGET=15.0 \
  cargo build --locked --release -p rowl-player-ios --target aarch64-apple-ios
cp target/aarch64-apple-ios/release/rowl-player-ios "$folder/rowl-player"
xcrun strip -x "$folder/rowl-player"
