#!/usr/bin/env bash
# K35/T5 COLRv1 olcumunu Honor telefonda (Android arm64) derler, cihaza gonderir, kosturur.
# Kullanim:
#   spikes/markup/scripts/colrv1-android.sh                 # varsayilan: /system/fonts/NotoColorEmoji.ttf
#   spikes/markup/scripts/colrv1-android.sh /system/fonts/NotoColorEmoji.ttf
#   COLRV1_FONT_LOCAL=/path/NotoColorEmoji.ttf spikes/markup/scripts/colrv1-android.sh
#     (verilen yazitipisini cihaza given-font.ttf olarak gonderip ayni olcumu kosar)
#   COLRV1_CBDT_LOCAL=/usr/share/fonts/.../NotoColorEmoji.ttf spikes/markup/scripts/colrv1-android.sh
#     (CBDT bicimli PC yazitipisini cihaza cbdt-font.ttf olarak gonderir; --compare-font ile yan yana cizim uretir)
# Cikti: results/colrv1-<cihaz>.json, results/colrv1-<cihaz>-stderr.txt ve results/colrv1-*.png
# Telefonla konusulan adb bloklarinin tamami tek flock altinda calisir; betik kendi kilidini alir.
set -euo pipefail
cd "$(dirname "$0")/.."

SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
NDK=$SDK/ndk/28.2.13676358
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
LINKER=$TC/aarch64-linux-android26-clang
if [ ! -x "$LINKER" ]; then
  echo "COLRV1_HATA: NDK baglayicisi bulunamadi: $LINKER (NDK 28.2.13676358 kurulu mu?)" >&2
  exit 1
fi
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$LINKER
export CC_aarch64_linux_android=$LINKER
export AR_aarch64_linux_android=$TC/llvm-ar

cargo build -p markup-spike --bin colrv1_probe --release --target aarch64-linux-android
OUT_BIN=target/android-colrv1/colrv1_probe
mkdir -p "$(dirname "$OUT_BIN")" results /tmp/claude-1000
cp target/aarch64-linux-android/release/colrv1_probe "$OUT_BIN"
"$TC/llvm-strip" "$OUT_BIN"
: "${COLRV1_FONT_LOCAL:=}"
: "${COLRV1_CBDT_LOCAL:=}"
export OUT_BIN COLRV1_FONT_LOCAL COLRV1_CBDT_LOCAL

run_on_phone() {
  local serial model remote_args="" arg
  serial=$(adb devices | awk '$2=="device"{print $1; exit}')
  if [ -z "$serial" ]; then
    echo "COLRV1_HATA: adb cihazi bulunamadi (telefon bagli ve yetkilendirilmis mi?)" >&2
    return 1
  fi
  model=$(adb -s "$serial" shell getprop ro.product.model | tr -d '\r' | tr -cs 'A-Za-z0-9._-' '-' | sed 's/^-*//; s/-*$//')
  [ -n "$model" ] || model=android
  echo "== cihaz $serial model $model"

  adb -s "$serial" shell mkdir -p /data/local/tmp/colrv1/results
  adb -s "$serial" push "$OUT_BIN" /data/local/tmp/colrv1/colrv1_probe >/dev/null
  adb -s "$serial" shell chmod +x /data/local/tmp/colrv1/colrv1_probe

  if [ -n "${COLRV1_FONT_LOCAL:-}" ]; then
    adb -s "$serial" push "$COLRV1_FONT_LOCAL" /data/local/tmp/colrv1/given-font.ttf >/dev/null
    remote_args="$remote_args /data/local/tmp/colrv1/given-font.ttf"
  fi
  if [ -n "${COLRV1_CBDT_LOCAL:-}" ]; then
    adb -s "$serial" push "$COLRV1_CBDT_LOCAL" /data/local/tmp/colrv1/cbdt-font.ttf >/dev/null
    remote_args="$remote_args --compare-font /data/local/tmp/colrv1/cbdt-font.ttf"
  fi
  for arg in "$@"; do
    remote_args="$remote_args $arg"
  done

  adb -s "$serial" shell "rm -rf /data/local/tmp/colrv1/results; mkdir -p /data/local/tmp/colrv1/results; /data/local/tmp/colrv1/colrv1_probe --device $model --out-dir /data/local/tmp/colrv1/results$remote_args" \
    > "results/colrv1-$model.json" 2> "results/colrv1-$model-stderr.txt"

  mkdir -p "results/colrv1-$model-device"
  adb -s "$serial" pull /data/local/tmp/colrv1/results "results/colrv1-$model-device" >/dev/null
  find "results/colrv1-$model-device" -name 'colrv1-*.png' -exec cp -n {} results/ \;
  echo "COLRV1_TAMAM model=$model json=results/colrv1-$model.json stderr=results/colrv1-$model-stderr.txt"
  ls -la "results/colrv1-$model.json" results/colrv1-*.png 2>/dev/null || true
}
export -f run_on_phone

flock /tmp/claude-1000/honor.lock bash -c 'run_on_phone "$@"' _ "$@"

echo "COLRV1_BITTI: sonuclar results/ altinda (colrv1-<cihaz>.json + PNG dosyalari)"
ls -la results/colrv1-*.json results/colrv1-*.png 2>/dev/null || true
