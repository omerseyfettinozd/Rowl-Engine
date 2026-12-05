#!/usr/bin/env bash
# K4/K5 masaüstü ölçümü: gerçek pencere + gerçek GPU, --release.
# Kullanım: scripts/measure.sh   (Wayland/Hyprland oturumunda)
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -q
R=results; S=screenshots; mkdir -p "$R" "$S"
for b in wgpu sdl; do
  bin=./target/release/rt-$b
  # 1) Sınırsız (Immediate) — gerçek kare maliyeti; 3 koşu × 10 sn.
  for i in 1 2 3; do
    RT_SECONDS=10 RT_OUT="$R/$b-unthrottled-$i.json" RT_T0_NS=$(date +%s%N) "$bin"
  done
  # 2) Dikey eşitlemeli (ekran 300 Hz) — gerçek oynatma koşulu.
  RT_VSYNC=1 RT_SECONDS=10 RT_OUT="$R/$b-vsync.json" RT_T0_NS=$(date +%s%N) "$bin"
  # 3) Soğuk sayılmayan ama ayrı açılış koşuları (1 sn).
  for i in 1 2 3; do
    RT_SECONDS=1 RT_OUT="$R/$b-startup-$i.json" RT_T0_NS=$(date +%s%N) "$bin"
  done
  # 4) Ekran görüntüleri: zaman sabitlenir, pencere grim ile yakalanır.
  for t in 1.0 2.45 2.75; do
    RT_VSYNC=1 RT_FREEZE=$t RT_SECONDS=3 RT_OUT=/dev/null "$bin" &
    pid=$!; sleep 1.5
    geo=$(hyprctl clients -j | python3 -c "import json,sys;c=[c for c in json.load(sys.stdin) if c['title']=='rt-$b'][0];print(f\"{c['at'][0]},{c['at'][1]} {c['size'][0]}x{c['size'][1]}\")")
    grim -g "$geo" "$S/$b-t$t.png"
    wait $pid
  done
done
# Depoya JPEG olarak girer (PNG ~1,8 MB/adet).
python3 -c "from PIL import Image;import glob
for f in glob.glob(\"$S/*.png\"): Image.open(f).convert(\"RGB\").save(f[:-4]+\".jpg\",quality=88)"
ls -la target/release/rt-wgpu target/release/rt-sdl
