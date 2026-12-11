#!/usr/bin/env bash
# K35/H emoji olcumunu Honor telefonda (Android arm64) derler, cihaza gonderir, kosturur.
# Kullanim:
#   spikes/markup/scripts/emoji-android.sh                # varsayilan: /system/fonts altindaki *Emoji* dosyalari
#   spikes/markup/scripts/emoji-android.sh /system/fonts/NotoColorEmoji.ttf
#   EMOJI_FONT_LOCAL=/usr/share/fonts/noto/NotoColorEmoji.ttf spikes/markup/scripts/emoji-android.sh
#     (CBDT bicimli PC yazitipisini cihaza given-font.ttf olarak gonderip ayni olcumu kosar)
# Cikti: results/emoji-<cihaz>.json, results/emoji-<cihaz>-stderr.txt ve results/emoji-*.png
# Telefonla konusulan adb bloklarinin tamami tek flock altinda calisir; betik kendi kilidini alir.
set -euo pipefail
cd "$(dirname "$0")/.."

SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
NDK=$SDK/ndk/28.2.13676358
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
LINKER=$TC/aarch64-linux-android26-clang
if [ ! -x "$LINKER" ]; then
  echo "EMOJI_HATA: NDK baglayicisi bulunamadi: $LINKER (NDK 28.2.13676358 kurulu mu?)" >&2
  exit 1
fi
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$LINKER
export CC_aarch64_linux_android=$LINKER
export AR_aarch64_linux_android=$TC/llvm-ar

cargo build -p markup-spike --bin emoji_probe --release --target aarch64-linux-android
OUT_BIN=target/android-emoji/emoji_probe
mkdir -p "$(dirname "$OUT_BIN")" results /tmp/claude-1000
cp target/aarch64-linux-android/release/emoji_probe "$OUT_BIN"
"$TC/llvm-strip" "$OUT_BIN"
: "${EMOJI_FONT_LOCAL:=}"
export OUT_BIN EMOJI_FONT_LOCAL

run_on_phone() {
  local serial model remote_args="" arg
  serial=$(adb devices | awk '$2=="device"{print $1; exit}')
  if [ -z "$serial" ]; then
    echo "EMOJI_HATA: adb cihazi bulunamadi (telefon bagli ve yetkilendirilmis mi?)" >&2
    return 1
  fi
  model=$(adb -s "$serial" shell getprop ro.product.model | tr -d '\r' | tr -cs 'A-Za-z0-9._-' '-' | sed 's/^-*//; s/-*$//')
  [ -n "$model" ] || model=android
  echo "== cihaz $serial model $model"

  adb -s "$serial" shell mkdir -p /data/local/tmp/emoji/results
  adb -s "$serial" push "$OUT_BIN" /data/local/tmp/emoji/emoji_probe >/dev/null
  adb -s "$serial" shell chmod +x /data/local/tmp/emoji/emoji_probe

  if [ -n "${EMOJI_FONT_LOCAL:-}" ]; then
    adb -s "$serial" push "$EMOJI_FONT_LOCAL" /data/local/tmp/emoji/given-font.ttf >/dev/null
    remote_args="$remote_args /data/local/tmp/emoji/given-font.ttf"
  fi
  for arg in "$@"; do
    remote_args="$remote_args $arg"
  done

  adb -s "$serial" shell "rm -rf /data/local/tmp/emoji/results; mkdir -p /data/local/tmp/emoji/results; /data/local/tmp/emoji/emoji_probe --device $model --out-dir /data/local/tmp/emoji/results$remote_args" \
    > "results/emoji-$model.json" 2> "results/emoji-$model-stderr.txt"

  mkdir -p "results/emoji-$model-device"
  adb -s "$serial" pull /data/local/tmp/emoji/results "results/emoji-$model-device" >/dev/null
  find "results/emoji-$model-device" -name 'emoji-*.png' -exec cp -n {} results/ \;
  echo "EMOJI_TAMAM model=$model json=results/emoji-$model.json stderr=results/emoji-$model-stderr.txt"
  ls -la "results/emoji-$model.json" results/emoji-*.png 2>/dev/null || true
}
export -f run_on_phone

flock /tmp/claude-1000/honor.lock bash -c 'run_on_phone "$@"' _ "$@"

echo "EMOJI_BITTI: sonuclar results/ altinda (emoji-<cihaz>.json + PNG dosyalari)"
ls -la results/emoji-*.json results/emoji-*.png 2>/dev/null || true
