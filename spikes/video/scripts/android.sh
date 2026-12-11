#!/usr/bin/env bash
# Android ölçümü: aarch64 derle, klipleri + ikiliyi telefona push et, koş, JSON çek.
# Kullanım: scripts/android.sh [build|run] [ikiliye ek argümanlar...]
#           ASM=1 scripts/android.sh [build|run] [ikiliye ek argümanlar...]
#             -> git rav1d/asm ikilisi (video-bench-rav1d-asm); klip seti aynı,
#                sonuç results/honor-rav1d-asm.json, sonra asm'siz rav1d
#                sonucuyla (results/android-DNY-NX9.json) blake3 karşılaştırması.
# Telefona dokunan her adb çağrısı tek flock /tmp/claude-1000/honor.lock bloğunda.
set -euo pipefail
cd "$(dirname "$0")/.."

SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
NDK=$SDK/ndk/28.2.13676358
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin

ACTION="${1:-run}"
if [ $# -gt 0 ]; then shift; fi

ASM_MODE="${ASM:-0}"
PORTABLE_RESULT="${PORTABLE_RESULT:-results/android-DNY-NX9.json}"
if [ "$ASM_MODE" = "1" ]; then
  # ASM ikilisi yalnız rav1d kullanır (MediaCodec kapalı), o yüzden API 26
  # clang yeter; normal ikili AMediaCodec (API 28) kullandığı için API 28.
  CLANG_API=26
  CARGO_BUILD_ARGS=(build --release --target aarch64-linux-android --no-default-features --features rav1d-git --bin video-bench-rav1d-asm)
  BIN=target/aarch64-linux-android/release/video-bench-rav1d-asm
  REMOTE_BIN=video-bench-rav1d-asm
else
  CLANG_API=28
  CARGO_BUILD_ARGS=(build --release --target aarch64-linux-android)
  BIN=target/aarch64-linux-android/release/video-bench
  REMOTE_BIN=video-bench
fi

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/aarch64-linux-android${CLANG_API}-clang
export CC_aarch64_linux_android=$TC/aarch64-linux-android${CLANG_API}-clang
export CXX_aarch64_linux_android=$TC/aarch64-linux-android${CLANG_API}-clang++
export AR_aarch64_linux_android=$TC/llvm-ar

cargo "${CARGO_BUILD_ARGS[@]}"
ls -la "$BIN"
[ "$ACTION" = build ] && exit 0

ls clips/*.ivf >/dev/null 2>&1 || { echo "HATA: önce scripts/make-clips.sh koşun (PC'de)"; exit 1; }

mkdir -p /tmp/claude-1000 results
EXTRA="$*"
# Isınma koşuları ikili içinde atılır (varsayılan 30 kare); ASM kipinde açıkça yaz.
if [ "$ASM_MODE" = "1" ] && [ -z "$EXTRA" ]; then
  EXTRA="--warmup-frames 30"
fi

(
  flock -x 9
  for s in $(adb devices | awk 'NR>1 && $2=="device"{print $1}'); do
    model=$(adb -s "$s" shell getprop ro.product.model | tr -d '\r')
    dev=$(printf '%s' "$model" | tr ' /' '__')
    echo "== $s $model"
    adb -s "$s" shell "mkdir -p /data/local/tmp/video/clips"
    adb -s "$s" push clips/. /data/local/tmp/video/clips/
    adb -s "$s" push "$BIN" "/data/local/tmp/video/$REMOTE_BIN"
    adb -s "$s" shell "chmod +x /data/local/tmp/video/$REMOTE_BIN"
    adb -s "$s" shell input keyevent KEYCODE_WAKEUP || true
    adb -s "$s" shell "cd /data/local/tmp/video && ./$REMOTE_BIN --clips clips --device '$dev' --out result.json $EXTRA"
    if [ "$ASM_MODE" = "1" ]; then
      adb -s "$s" pull /data/local/tmp/video/result.json "results/honor-rav1d-asm.json"
      ls -la "results/honor-rav1d-asm.json"
    else
      adb -s "$s" pull /data/local/tmp/video/result.json "results/android-$dev.json"
      ls -la "results/android-$dev.json"
    fi
  done
) 9>/tmp/claude-1000/honor.lock

# ASM kipinde çıktı doğruluğu: asm rav1d özetleri asm'siz rav1d ile aynı olmalı.
# Önce tüm karelerin kümülatif Y-plane blake3'ü (all_frames_y_blake3), yoksa
# eski sonuçlardaki gibi ilk karenin y_blake3'ü karşılaştırılır. Bu blok PC'de
# koşar; telefon kilidi yukarıda bırakıldı.
if [ "$ASM_MODE" = "1" ]; then
  [ -f "$PORTABLE_RESULT" ] || { echo "HATA: asm'siz rav1d karşılaştırma sonucu yok: $PORTABLE_RESULT (önce ASM=0 ile koşun)"; exit 1; }
  python3 - "$PORTABLE_RESULT" "results/honor-rav1d-asm.json" "results/honor-rav1d-asm-check.json" <<'PY'
import json
import sys

portable_path, asm_path, check_path = sys.argv[1], sys.argv[2], sys.argv[3]


def load(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def frame_hash(row):
    if row is None:
        return None, None
    if row.get("all_frames_y_blake3"):
        return row["all_frames_y_blake3"], "all_frames_y_blake3"
    return (row.get("first_frame") or {}).get("y_blake3"), "first_frame.y_blake3"


def rows_by_key(data, decoders):
    out = {}
    for row in data.get("rows", []):
        if row.get("decoder") in decoders and "error" not in row:
            key = (row.get("clip"), json.dumps(row.get("threads"), sort_keys=True))
            out[key] = row
    return out


portable = rows_by_key(load(portable_path), {"rav1d"})
asm = rows_by_key(load(asm_path), {"rav1d-asm", "rav1d"})

comparison = []
for key in sorted(asm):
    clip, threads_json = key
    asm_row = asm[key]
    portable_row = portable.get(key)
    # Compare the same field on both sides: all-frames hash only when both
    # rows carry it, otherwise the first-frame hash (older portable runs).
    both_all = bool(portable_row) and bool(asm_row.get("all_frames_y_blake3")) and bool(portable_row.get("all_frames_y_blake3"))
    if both_all:
        asm_hash, asm_field = asm_row["all_frames_y_blake3"], "all_frames_y_blake3"
        portable_hash, portable_field = portable_row["all_frames_y_blake3"], "all_frames_y_blake3"
    else:
        asm_hash, asm_field = (asm_row.get("first_frame") or {}).get("y_blake3"), "first_frame.y_blake3"
        portable_hash, portable_field = ((portable_row or {}).get("first_frame") or {}).get("y_blake3"), "first_frame.y_blake3"
    asm_frames = asm_row.get("frames")
    portable_frames = portable_row.get("frames") if portable_row else None
    frames_equal = portable_row is not None and asm_frames == portable_frames
    hash_equal = (
        asm_hash is not None
        and portable_hash is not None
        and asm_hash == portable_hash
    )
    entry = {
        "clip": clip,
        "threads": asm_row.get("threads"),
        "asm_frames": asm_frames,
        "portable_frames": portable_frames,
        "frames_equal": frames_equal,
        "asm_hash_field": asm_field,
        "portable_hash_field": portable_field,
        "asm_blake3": asm_hash,
        "portable_blake3": portable_hash,
        "hash_equal": hash_equal,
        "equal": bool(frames_equal and hash_equal),
    }
    comparison.append(entry)
    if not entry["equal"]:
        print(
            "UYUMSUZLUK: %s threads=%s asm=%s portable=%s (kare asm=%s portable=%s)"
            % (clip, threads_json, asm_hash, portable_hash, asm_frames, portable_frames)
        )

all_equal = bool(comparison) and all(c["equal"] for c in comparison)
report = {
    "portable_result": portable_path,
    "asm_result": asm_path,
    "checked_rows": len(comparison),
    "all_equal": all_equal,
    "comparison": comparison,
}
with open(check_path, "w", encoding="utf-8") as fh:
    json.dump(report, fh, indent=2, ensure_ascii=False)
    fh.write("\n")

print(
    "KARŞILAŞTIRMA: %d satır denetlendi, tamamı eşit=%s (rapor: %s)"
    % (len(comparison), "evet" if all_equal else "HAYIR", check_path)
)
sys.exit(0 if all_equal else 1)
PY
  ls -la "results/honor-rav1d-asm.json" "results/honor-rav1d-asm-check.json"
fi
