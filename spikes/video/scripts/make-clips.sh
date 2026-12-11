#!/usr/bin/env bash
# PC: ffmpeg ile ölçüm kliplerini üretir. AV1 (libsvtav1 preset 6, crf 30/40)
# IVF + AV1/H.264 MP4, 20 sn, 30 fps, 720p ve 1080p.
# Kullanım: scripts/make-clips.sh   (MEADOW=... ile meadow.jpg yolu gösterilebilir)
set -euo pipefail
cd "$(dirname "$0")/.."

MEADOW="${MEADOW:-../../samples/first_light/Assets/images/meadow.jpg}"
mkdir -p clips

ENCODERS=$(ffmpeg -hide_banner -encoders 2>/dev/null)  # grep -q + pipefail would trip on SIGPIPE
for enc in libsvtav1 libx264; do
  grep -q " $enc " <<<"$ENCODERS" \
    || { echo "HATA: ffmpeg içinde $enc kodlayıcısı yok"; exit 1; }
done
[ -f "$MEADOW" ] || { echo "HATA: meadow.jpg bulunamadı: $MEADOW (MEADOW=... ile gösterin)"; exit 1; }

# $1 kind (sahne|hareketli), $2 WxH, $3 çıkış yolu, kalanı: kodlayıcı argümanları
make_variant() {
  local kind=$1 wh=$2 out=$3; shift 3
  if [ "$kind" = sahne ]; then
    # Durağan arka plan + yavaş kayan "karakter" kutusu + başta/sonda kararan geçiş (fade).
    ffmpeg -y -loglevel error -loop 1 -framerate 30 -i "$MEADOW" \
      -f lavfi -i "color=c=0x8a5a33:s=180x260:r=30:d=20" \
      -filter_complex "[0:v]scale=${wh/x/:}:force_original_aspect_ratio=increase,crop=${wh/x/:},setsar=1[bg];[1:v]format=yuv420p[chr];[bg][chr]overlay=x='40+t*35':y='H-320':format=auto,fade=t=in:st=0:d=1,fade=t=out:st=18:d=2,format=yuv420p[v]" \
      -map "[v]" -t 20 -r 30 "$@" "$out"
  else
    # Yüksek hareket: testsrc2 (zaman kodu, desenler, kayan bloklar).
    ffmpeg -y -loglevel error -f lavfi -i "testsrc2=duration=20:size=${wh}:rate=30" \
      -t 20 -r 30 "$@" "$out"
  fi
  echo "üretildi: $out"
}

for spec in "1280x720 720p" "1920x1080 1080p"; do
  set -- $spec; wh=$1; tag=$2
  for kind in sahne hareketli; do
    make_variant "$kind" "$wh" "clips/$kind-$tag-svt-crf30.ivf" -c:v libsvtav1 -preset 6 -crf 30 -pix_fmt yuv420p -f ivf
    make_variant "$kind" "$wh" "clips/$kind-$tag-svt-crf40.ivf" -c:v libsvtav1 -preset 6 -crf 40 -pix_fmt yuv420p -f ivf
    make_variant "$kind" "$wh" "clips/$kind-$tag-av1.mp4"        -c:v libsvtav1 -preset 6 -crf 30 -pix_fmt yuv420p -f mp4
    make_variant "$kind" "$wh" "clips/$kind-$tag-h264.mp4"       -c:v libx264 -preset medium -crf 23 -pix_fmt yuv420p -f mp4
  done
done

python3 - <<'PYEOF'
import json, os
files = []
for name in sorted(os.listdir("clips")):
    if name.endswith((".ivf", ".mp4")):
        files.append({"file": name, "bytes": os.path.getsize(os.path.join("clips", name))})
with open("clips/clips.json", "w") as f:
    json.dump({"clips": files}, f, indent=2)
print(f"clips.json: {len(files)} klip")
PYEOF
