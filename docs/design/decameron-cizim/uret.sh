#!/usr/bin/env bash
# Verilen komutu "kart serbest, boost kapalı, fan son hız" ile koşar; bitince önceki moda döner.
# Kullanım: uret.sh <komut...>
set -u
exec 9>"$HOME/.cache/rowl-cizim/uret.kilit"
flock -n 9 || { echo "başka bir üretim sürüyor" >&2; exit 1; }
profil() { r9tctl status | python3 -c 'import json,sys;print(json.load(sys.stdin)["authority"].get("active_profile") or "")'; }
once=$(profil)
case "$once" in library|quiet|balanced_cool|daily_cool|gaming_cool|smooth|sweet_spot|turbo) ;; *) echo "bilinmeyen mod '$once'; bitince Dengeli'ye dönülecek" >&2; once=balanced_cool;; esac
geri() { r9tctl call thermal_preset "{\"preset\":\"$once\"}" >/dev/null || echo "UYARI: eski moda dönülemedi" >&2; }
trap geri EXIT
trap 'exit 130' INT TERM HUP
r9tctl call thermal_preset '{"preset":"daily_cool"}' >/dev/null || exit 1
r9tctl call fan_boost '{}' >/dev/null || exit 1
"$@" 9>&- &
is=$!
trap 'kill $is 2>/dev/null; wait $is; exit 130' INT TERM HUP
wait $is
