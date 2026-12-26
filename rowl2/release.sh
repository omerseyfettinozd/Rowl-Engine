#!/usr/bin/env bash
# Makes what people download to get the editor:
#   ./release.sh <folder> <version> <key file> <players> [linux] [windows]
# The key signs the editor; whoever has it can make updates for everybody, so it stays secret, and
# without it nobody gets updates any more. <players> is a folder made by players.sh. Whole updates
# of older versions that lie in <folder> make a small one for those who have them.
# Windows needs MinGW-w64 and `rustup target add x86_64-pc-windows-gnu`.
set -euo pipefail
export LC_ALL=C DOTNET_CLI_TELEMETRY_OPTOUT=1
[ $# -ge 4 ] || { sed -n '2,9s/^# \?//p' "$0" >&2; exit 2; }
out=$(realpath -m "$1") version=$2 key=$(realpath -m "$3") players=$(realpath "$4")
shift 4
cd "$(dirname "$0")"
work=$(mktemp -d "${TMPDIR:-/tmp}/rowl-release-XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"
cargo build --locked --release -q -p rowl-release

for system in "${@:-linux}"; do
  editor=$work/$system
  case $system in
    linux) id=linux-x64 ;;
    windows) id=win-x64 ;;
    *) echo "unknown: $system" >&2; exit 2 ;;
  esac
  # The lock files say which versions, but nothing of the parts for other systems.
  locks=$work/locks-$system
  mkdir -p "$locks"
  for lock in editor/src/*/packages.lock.json; do
    cp "$lock" "$locks/$(basename "$(dirname "$lock")").lock.json"
  done
  dotnet publish editor/src/Rowl.Editor.Desktop -c Release -r $id --self-contained -nologo -v q \
    -p:DebugType=none -p:ReleaseLocks="$locks" -p:Version="$version" \
    --artifacts-path "$work/artifacts" -o "$editor"
  rm -f "$editor"/*.pdb "$editor/createdump" "$editor/createdump.exe"
  cp -r "$players" "$editor/players"
  # Whoever gets the editor gets the terms of all that is inside of it, among them those of libgit2.
  cp editor/LICENSE "$editor/LICENSE.txt"
  cargo xtask notices "$editor/NOTICES.txt" --editor "$editor/rowl-editor.deps.json"
  if [ $system = linux ]; then
    cargo build --locked --release -q -p rowl-ffi -p rowl-start
    strip -o "$editor/librowl_ffi.so" target/release/librowl_ffi.so
    strip -o "$work/rowl" target/release/rowl-start
    made=(--start "$work/rowl" --program rowl-editor)
  else
    # As in players.sh: no library of MinGW is left outside.
    library=$PWD/target/mingw
    mkdir -p "$library"
    cp "$(x86_64-w64-mingw32-gcc -print-file-name=libstdc++.a)" "$library/"
    flags="-Ctarget-feature=+crt-static"$'\x1f'"-Lnative=$library"$'\x1f'"-Clink-arg=-static"
    CARGO_ENCODED_RUSTFLAGS=$flags \
      cargo build --locked --release -q -p rowl-ffi -p rowl-start --target x86_64-pc-windows-gnu
    built=target/x86_64-pc-windows-gnu/release
    x86_64-w64-mingw32-strip -o "$editor/rowl_ffi.dll" "$built/rowl_ffi.dll"
    x86_64-w64-mingw32-strip -o "$work/rowl.exe" "$built/rowl-start.exe"
    made=(--start "$work/rowl.exe" --program rowl-editor.exe
      --setup "$players/windows-x86_64/rowl-setup.exe")
  fi
  for older in "$out/rowl-$system-"*.rowlupdate; do
    [ -e "$older" ] || continue
    case $older in
      *-small.rowlupdate | "$out/rowl-$system-$version.rowlupdate") ;;
      *) made+=(--older "$older") ;;
    esac
  done
  target/release/rowl-release "$editor" "$out" --version "$version" --name "rowl-$system" \
    --key "$key" "${made[@]}"
done
