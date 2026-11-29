#!/usr/bin/env bash
# Lisanssız test sesleri: ffmpeg sentez tonları → OGG Vorbis (48 kHz).
# Küçük dosyalar depoda; 10 dk'lık dosya yalnız ölçümde üretilir (assets/gen/, git dışı).
set -euo pipefail
cd "$(dirname "$0")/../assets"
enc=(-c:a libvorbis -q:a 2 -ar 48000)
ff() { ffmpeg -hide_banner -loglevel error -y "$@"; }
# Müzik A: La minör akor, yavaş tremolo, stereo
ff -f lavfi -i "aevalsrc='0.18*(sin(2*PI*220*t)+sin(2*PI*261.63*t)+sin(2*PI*329.63*t))*(0.8+0.2*sin(2*PI*0.5*t))|0.18*(sin(2*PI*220*t)+sin(2*PI*261.63*t)+sin(2*PI*329.63*t))*(0.8+0.2*sin(2*PI*0.5*t+1))':s=48000:d=20" "${enc[@]}" music_a.ogg
# Müzik B: Fa majör akor
ff -f lavfi -i "aevalsrc='0.18*(sin(2*PI*174.61*t)+sin(2*PI*220*t)+sin(2*PI*261.63*t))*(0.8+0.2*sin(2*PI*0.3*t))|0.18*(sin(2*PI*174.61*t)+sin(2*PI*220*t)+sin(2*PI*261.63*t))*(0.8+0.2*sin(2*PI*0.3*t+1))':s=48000:d=20" "${enc[@]}" music_b.ogg
# Konuşma benzeri: 3 sn, hece zarflı değişken perde
ff -f lavfi -i "aevalsrc='0.35*sin(2*PI*(180+40*sin(2*PI*3*t))*t)*abs(sin(2*PI*2.5*t))':s=48000:d=3:c=mono" "${enc[@]}" voice.ogg
# Efekt: 0.3 sn sönümlü çan (8 farklı perde)
for i in 0 1 2 3 4 5 6 7; do
  f=$((600 + i*110))
  ff -f lavfi -i "aevalsrc='0.4*sin(2*PI*${f}*t)*exp(-12*t)*min(1\,t*200)':s=48000:d=0.3:c=mono" "${enc[@]}" "sfx_${i}.ogg"
done
# Ortam: 20 sn hafif filtrelenmiş gürültü
ff -f lavfi -i "anoisesrc=c=pink:a=0.05:d=8:r=48000" -af "lowpass=f=800" "${enc[@]}" ambience.ogg
# UI tık: 50 ms
ff -f lavfi -i "aevalsrc='0.3*sin(2*PI*1500*t)*exp(-60*t)*min(1\,t*400)':s=48000:d=0.05:c=mono" "${enc[@]}" ui.ogg
# Uzun dosyalar (git dışı): 30 sn ve 10 dk — bellek karşılaştırması için
mkdir -p gen
ff -stream_loop -1 -i music_a.ogg -t 30 "${enc[@]}" gen/long_30s.ogg
ff -stream_loop -1 -i music_a.ogg -t 600 "${enc[@]}" gen/long_10min.ogg

# Opus sürümleri (libopus ile kodlanır; Ogg Opus kabı, 48 kHz)
openc=(-c:a libopus -b:a 64k -ar 48000)
ff -i music_a.ogg -c:a libopus -b:a 24k -ar 48000 music_a.opus
ff -i music_b.ogg -c:a libopus -b:a 24k -ar 48000 music_b.opus
ff -i gen/long_30s.ogg "${openc[@]}" gen/long_30s.opus
ff -i gen/long_10min.ogg "${openc[@]}" gen/long_10min.opus
ls -la *.opus gen/*.opus
