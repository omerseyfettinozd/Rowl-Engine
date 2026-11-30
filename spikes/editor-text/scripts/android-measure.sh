#!/usr/bin/env bash
# Honor ölçümü: kip × uzunluk × 3 koşu (PR #25 ile aynı senaryo yolu). Çıktı: results/android-honor/
# Kullanım: scripts/android-measure.sh <seri>
set -uo pipefail
cd "$(dirname "$0")/.."
A="adb -s $1"; R=results/android-honor; mkdir -p "$R"
P=com.rowl.k41text; ACT=$P/.MainActivity
# Kilitliyse ölçme.
$A shell dumpsys window | grep -q 'isKeyguardShowing=true' && { echo "EKRAN KİLİTLİ: ölçülmedi"; exit 2; }
$A shell dumpsys activity top | head -8 > "$R/activity-before.txt"
$A install -r target/android/$P-Signed.apk | tail -1
for run in ${RUNS:-1 2 3}; do
  for chars in ${CHARS:-500 5400 20000}; do
    for mode in ${MODES:-textbox edit lines}; do
      n=$mode-$chars-$run
      $A shell am force-stop $P; command sleep 2; $A logcat -c
      $A shell "setprop debug.k41.mode $mode; setprop debug.k41.chars $chars; setprop debug.k41.bench 1"
      $A shell am start -n $ACT >/dev/null
      for _ in $(seq 1 150); do
        $A logcat -d -s k41:I | grep -q 'K41_REPORT {' && break; command sleep 2
      done
      $A logcat -d -s k41:I | grep -o 'K41_REPORT {.*' | sed 's/^K41_REPORT //' > "$R/$n.json"
      $A shell dumpsys meminfo $P | grep -E 'TOTAL PSS' | head -1 > "$R/$n.meminfo"
      # Koşu sonunda uygulama hâlâ önde miydi? Değilse sayı geçersiz.
      focus=$($A shell dumpsys window | grep -m1 mCurrentFocus)
      echo "$n: $(grep -o '"key_ms":{[^}]*}' "$R/$n.json") $(grep -o '"key_typed":[0-9]*' "$R/$n.json")"
      case "$focus" in *$P*) ;; *) echo "  UYARI odak: $focus" | tee "$R/$n.invalid" ;; esac
      $A shell am force-stop $P
    done
  done
done
$A shell "setprop debug.k41.mode ''; setprop debug.k41.chars ''; setprop debug.k41.bench ''"
