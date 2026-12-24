#!/usr/bin/env bash
# Looks at the Rust code for macOS and iOS on a computer that has no tools of Apple:
#   ./check-apple.sh
# Libraries in C are not made: a stand-in for their compiler says yes to everything and leaves
# empty files. So this finds what does not fit together in Rust, and nothing about linking or
# running; for that `apps/rowl-player-apple` needs a Mac.
set -euo pipefail
cd "$(dirname "$0")"
tools=$(mktemp -d)
trap 'rm -rf "$tools"' EXIT
cat > "$tools/tool" <<'TOOL'
#!/usr/bin/env bash
case "$(basename "$0")" in
  xcrun)
    case "$*" in *version*) echo 26.0 ;; *) echo "$SDKROOT" ;; esac
    exit 0
    ;;
  ar) out=$2 ;;
  *) out= ;;
esac
while [ $# -gt 0 ]; do
  case "$1" in
    --version | -v) echo "Apple clang version 17.0.0 (clang-1700.0.13.5)" ;;
    -o) out=$2 && shift ;;
    *.a) [ -n "$out" ] || out=$1 ;;
  esac
  shift
done
[ -z "$out" ] || : > "$out"
TOOL
chmod +x "$tools/tool"
for name in xcrun clang clang++ ar ranlib libtool; do ln -s tool "$tools/$name"; done
export PATH="$tools:$PATH" CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target}/apple
look() { # target sdk packages...
  local target=$1 sdk=$tools/$2.platform/Developer/SDKs/$2.sdk env=${1//-/_}
  shift 2
  mkdir -p "$sdk"
  env SDKROOT="$sdk" IPHONEOS_DEPLOYMENT_TARGET=15.0 "CC_$env=$tools/clang" \
    "CXX_$env=$tools/clang++" "AR_$env=$tools/ar" \
    cargo clippy --locked --target "$target" "$@" -- -D warnings
}
look aarch64-apple-darwin MacOSX -p rowl-player -p rowl-ffi -p rowl-start
look aarch64-apple-ios iPhoneOS -p rowl-player-ios -p rowl-stage
