#!/usr/bin/env bash
# Makes the players that exported games are made of (rowl-pack), for every system that this
# computer can build for:
#   ./players.sh <folder> [linux] [windows] [android] [web] [macos] [ios]
# Windows needs MinGW-w64 and `rustup target add x86_64-pc-windows-gnu`, Android the SDK and NDK,
# and the web what `apps/rowl-player-web/env.sh` says. The last two need a Mac with Xcode; nobody
# has tried them yet.
set -euo pipefail
export LC_ALL=C
mkdir -p "$1"
folder=$(cd "$1" && pwd)
shift
cd "$(dirname "$0")"
for system in "${@:-linux}"; do
  case $system in
    linux)
      cargo build --locked --release -p rowl-player
      mkdir -p "$folder/linux-x86_64"
      strip -o "$folder/linux-x86_64/rowl-player" target/release/rowl-player
      ;;
    windows)
      # Players of a game have none of the libraries of MinGW, so they go into the program. The
      # linker takes the first libstdc++ that it finds, and here that is one it can put inside.
      library=$PWD/target/mingw
      mkdir -p "$library"
      cp "$(x86_64-w64-mingw32-gcc -print-file-name=libstdc++.a)" "$library/"
      # Between flags there is a sign of its own, since the folder may have a space in its name.
      flags="-Ctarget-feature=+crt-static"$'\x1f'"-Lnative=$library"$'\x1f'"-Clink-arg=-static"
      CARGO_ENCODED_RUSTFLAGS=$flags \
        cargo build --locked --release -p rowl-player -p rowl-setup --target x86_64-pc-windows-gnu
      mkdir -p "$folder/windows-x86_64"
      for program in rowl-player rowl-setup; do
        x86_64-w64-mingw32-strip -o "$folder/windows-x86_64/$program.exe" \
          "target/x86_64-pc-windows-gnu/release/$program.exe"
      done
      ;;
    android) apps/rowl-player-android/build.sh "$folder/android/player.apk" arm64-v8a x86_64 ;;
    web) apps/rowl-player-web/build.sh "$folder/web" ;;
    macos)
      [ "$(uname -s)" = Darwin ] || { echo "a player for macOS needs a Mac" >&2; exit 2; }
      programs=()
      for target in aarch64-apple-darwin x86_64-apple-darwin; do
        rustup target add "$target"
        MACOSX_DEPLOYMENT_TARGET=11.0 cargo build --locked --release -p rowl-player --target "$target"
        programs+=("target/$target/release/rowl-player")
      done
      mkdir -p "$folder/macos"
      lipo -create -output "$folder/macos/rowl-player" "${programs[@]}"
      # Macs run no program without a signature; this one names nobody.
      strip -x "$folder/macos/rowl-player"
      codesign --force --sign - "$folder/macos/rowl-player"
      ;;
    ios) apps/rowl-player-ios/build.sh "$folder/ios" ;;
    *) echo "unknown: $system" >&2; exit 2 ;;
  esac
  # What the engine can do now; the editor does not take a player that could do less.
  case $system in linux | windows) made=$system-x86_64 ;; *) made=$system ;; esac
  cp api/rowl-api.json "$folder/$made.api.json"
done
cargo xtask notices "$folder/NOTICES.txt"
du -sh "$folder"/*
