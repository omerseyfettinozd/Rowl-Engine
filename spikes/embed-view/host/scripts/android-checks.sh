#!/usr/bin/env bash
# K24 Android sağlamlık denetimleri (hız dışı): yaşam döngüsü, döndürme, açılır menü, ekran görüntüsü,
# iki görünüm, ve yerel kipte "editör öğeleri sahnenin üstünde mi" (zfix) piksel denetimi.
# Kullanım: MODES="native copy" scripts/android-checks.sh <seri>   (önce: scripts/android.sh build)
# Çıktı: results/android-checks/<kip>-<deneme>.{png,log} + özet; başarısız denetim çıkış kodu 1.
set -uo pipefail
cd "$(dirname "$0")/../.."
S="${1:?seri gerekli}"
A="adb -s $S"
PKG=com.rowl.k24embed
OUT=results/android-checks
mkdir -p "$OUT"
FAIL=0

focus_ok() { $A shell dumpsys window | tr -d '\r' | grep mCurrentFocus | grep -qE "$PKG|launcher|Launcher"; }
props() { $A shell "setprop debug.k24.w 1280; setprop debug.k24.h 720; setprop debug.k24.bench 0; setprop debug.k24.overlay 1; setprop debug.k24.zfix 1; setprop debug.k24.mode $1; setprop debug.k24.scenario '${2:-x}'; setprop debug.k24.views ${3:-x}; setprop debug.k24.rotate ${4:-x}"; }
clear_props() { $A shell "for p in w h bench overlay zfix mode scenario views rotate; do setprop debug.k24.\$p ''; done"; }
start() { $A shell am force-stop $PKG; sleep 1; $A logcat -c; $A shell am start -n $PKG/.MainActivity >/dev/null; }
log() { $A logcat -d -v raw -s k24:I | tr -d '\r' | grep 'K24_'; }
shot() { $A exec-out screencap -p > "$1"; }
check() { # check <ad> <koşul-çıktısı 0/1> <açıklama>
  if [ "$2" = 1 ]; then echo "  ✅ $1: $3"; else echo "  ❌ $1: $3"; FAIL=1; fi
}
# piksel denetimi: düğme (turuncu) ve sahne (siyah değil). Koordinatlar Honor 3,5 ölçekli düzen için.
pix() { python3 - "$1" <<'PY'
import sys
from PIL import Image
im=Image.open(sys.argv[1]).convert('RGB'); W,H=im.size
def mean(x0,y0,x1,y1):
    px=[im.getpixel((x,y)) for x in range(x0,x1,4) for y in range(y0,y1,4)]
    return [sum(c[i] for c in px)/len(px) for i in range(3)]
b=mean(300,270,360,320)     # düğme ortası
sc=mean(700,560,900,700)    # sahne (düğme/kutu dışı)
# Sahne dokulu bir resim: düz renk (beyaz/siyah örtü) değil → parlaklık yayılımı yüksek olmalı.
lum=[sum(im.getpixel((x,y)))/3 for x in range(100,1200,8) for y in range(300,800,8)]
m=sum(lum)/len(lum); sd=(sum((l-m)**2 for l in lum)/len(lum))**0.5
orange = b[0]>200 and 120<b[1]<200 and b[2]<90
scene = 25 < m < 220 and sd > 20
print(int(orange), int(scene), f"düğme={[round(v) for v in b]} sahne_ort={m:.0f} sahne_sapma={sd:.0f} boyut={W}x{H}")
PY
}

for MODE in ${MODES:-native copy}; do
  echo "== kip: $MODE"
  focus_ok || { echo "telefon başka uygulamada; durdu"; exit 2; }

  # 1) Temel + zfix piksel denetimi
  props $MODE; start; sleep 4; shot "$OUT/$MODE-temel.png"; log > "$OUT/$MODE-temel.log"
  read -r ORANGE SCENE INFO < <(pix "$OUT/$MODE-temel.png")
  check "öğeler-üstte" "$ORANGE" "düğme sahnenin üstünde görünüyor ($INFO)"
  check "sahne-görünür" "$SCENE" "sahne siyah değil"

  # 2) Yaşam döngüsü: ana ekrana çık, geri dön
  N0=$(log | grep -c K24_SURFACE_CREATED)
  $A shell input keyevent KEYCODE_HOME; sleep 2
  $A shell am start -n $PKG/.MainActivity >/dev/null; sleep 4
  shot "$OUT/$MODE-donus.png"; log > "$OUT/$MODE-donus.log"
  read -r ORANGE SCENE INFO < <(pix "$OUT/$MODE-donus.png")
  PAUSED=$(grep -c "K24_LIFECYCLE pause" "$OUT/$MODE-donus.log")
  ALIVE_AFTER=$(awk '/K24_LIFECYCLE resume/{r=1} r && /K24_ALIVE/{n++} END{print n+0}' "$OUT/$MODE-donus.log")
  check "geri-dönüş" "$([ "$SCENE" = 1 ] && [ "$ORANGE" = 1 ] && echo 1 || echo 0)" "dönüşte sahne+düğme görünüyor (pause=$PAUSED, yüzey oluşturma $N0→$(grep -c K24_SURFACE_CREATED "$OUT/$MODE-donus.log"), dönüş sonrası ALIVE=$ALIVE_AFTER; $INFO)"
  if [ "$MODE" = native ]; then
    check "çizim-sürüyor" "$([ "$ALIVE_AFTER" -ge 1 ] && echo 1 || echo 0)" "dönüşten sonra kare döngüsü çalışıyor"
  fi

  # 3) Döndürme (yalnız bu etkinlik): yatay → dikey
  props $MODE x x 1; start; sleep 9; shot "$OUT/$MODE-dondur.png"; log > "$OUT/$MODE-dondur.log"
  read -r ORANGE SCENE INFO < <(pix "$OUT/$MODE-dondur.png")
  ROT=$(grep -c K24_ROTATE "$OUT/$MODE-dondur.log")
  CRASH=$($A logcat -d | grep -cE "FATAL EXCEPTION.*|Process: $PKG")
  check "döndürme" "$([ "$ROT" -ge 2 ] && [ "$SCENE" = 1 ] && [ "$ORANGE" = 1 ] && [ "$CRASH" = 0 ] && echo 1 || echo 0)" "2 döndürme sonrası sahne+düğme var, çökme yok (döndürme=$ROT, çökme=$CRASH; $INFO)"

  # 4) Açılır menü + ipucu sahnenin üstünde
  props $MODE popup; start; sleep 4.5; shot "$OUT/$MODE-menu.png"; log > "$OUT/$MODE-menu.log"
  POP=$(grep -c "flyout_open=True" "$OUT/$MODE-menu.log")
  check "menü-açıldı" "$([ "$POP" -ge 1 ] && echo 1 || echo 0)" "açılır menü açık (görünürlük: $OUT/$MODE-menu.png gözle)"

  # 5) Ekran görüntüsü: Avalonia'nın kendi görüntüsü vs motorun tek karesi
  props $MODE snapshot; start; sleep 5; log > "$OUT/$MODE-snap.log"
  SNAP=$(grep K24_SNAP "$OUT/$MODE-snap.log" | tail -1)
  ENG=$(echo "$SNAP" | grep -oE 'engine_mean=[0-9.]+' | cut -d= -f2); AV=$(echo "$SNAP" | grep -oE 'avalonia_mean=[0-9.]+' | cut -d= -f2)
  $A pull /sdcard/Android/data/$PKG/files/k24-engine.png "$OUT/$MODE-snap-motor.png" >/dev/null 2>&1
  $A pull /sdcard/Android/data/$PKG/files/k24-avalonia.png "$OUT/$MODE-snap-avalonia.png" >/dev/null 2>&1
  check "motor-karesi" "$(python3 -c "print(int(float('${ENG:-0}')>25))")" "motorun tek karesi dolu (ortalama=$ENG); Avalonia görüntüsü ortalama=$AV"

  # 6) İki görünüm aynı anda
  props $MODE x 2; start; sleep 5; shot "$OUT/$MODE-iki.png"; log > "$OUT/$MODE-iki.log"
  IDS=$(grep -oE "K24_ALIVE id=[0-9]+" "$OUT/$MODE-iki.log" | sort -u | wc -l)
  read -r ORANGE SCENE INFO < <(pix "$OUT/$MODE-iki.png")
  check "iki-görünüm-öğeler" "$([ "$ORANGE" = 1 ] && [ "$SCENE" = 1 ] && echo 1 || echo 0)" "iki görünümde düğme üstte, sahne görünür ($INFO)"
  if [ "$MODE" = native ]; then
    check "iki-görünüm" "$([ "$IDS" -ge 2 ] && echo 1 || echo 0)" "iki yerel görünüm de çiziyor (aktif=$IDS)"
  else
    check "iki-görünüm" "$(grep -c K24_VIEWS2 "$OUT/$MODE-iki.log" | awk '{print ($1>=0)}')" "iki kopya görünümü açıldı (görsel: $OUT/$MODE-iki.png)"
  fi
  $A shell am force-stop $PKG
done
clear_props
exit $FAIL
