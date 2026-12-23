#!/usr/bin/env bash
# Test sesleri: ffmpeg sentezi + espeak-ng konuşması (lisans sorunu yok). Kullanım: scripts/ses-uret.sh <çıktı klasörü>
set -euo pipefail
O=$1; mkdir -p "$O"; cd "$O"
ff() { ffmpeg -hide_banner -loglevel error -y "$@"; }
espeak-ng -v tr -s 150 -w k.wav "Yağmur bütün gece dinmedi. Defne pencerenin önünde oturup sokak lambasının altında büyüyen su birikintisini izledi. Işık her damlada kırılıyor, sonra yeniden toparlanıyordu. Gelmeyecek, dedi kendi kendine, ama sesi inandırıcı çıkmadı. Yaşlı adam kapıyı araladı ve fısıldadı. Sonra sessizlik çöktü, gece ağır ağır ilerledi."
ff -i k.wav -ar 48000 -ac 1 konusma.wav
# Akorlar + titreşim + vuruş + gürültü; iki kanal farklı.
ff -f lavfi -i "aevalsrc='0.16*(sin(2*PI*220*t)+sin(2*PI*277.18*t*(1+0.0005*sin(5*t)))+0.7*sin(2*PI*329.63*t))*(0.6+0.4*sin(2*PI*0.5*t))+0.35*exp(-18*mod(t,0.5))*sin(2*PI*70*t)+0.12*exp(-60*mod(t+0.25,0.5))*(2*random(0)-1)+0.05*sin(2*PI*3520*t)*exp(-6*mod(t,0.25))|0.16*(sin(2*PI*220.6*t)+sin(2*PI*415.3*t)+0.7*sin(2*PI*659.25*t))*(0.6+0.4*cos(2*PI*0.5*t))+0.35*exp(-18*mod(t,0.5))*sin(2*PI*70*t)+0.12*exp(-60*mod(t+0.25,0.5))*(2*random(1)-1)':s=48000:d=30" muzik.wav
op() { ff -i "$1" -c:a libopus "${@:3}" "$2.opus"; }
op muzik.wav muzik-128k -b:a 128k
op muzik.wav muzik-64k -b:a 64k
op muzik.wav muzik-10ms -b:a 96k -frame_duration 10
op konusma.wav konusma-silk-16k -b:a 16k -application voip
op konusma.wav konusma-hibrit-32k -b:a 32k -application voip
op konusma.wav konusma-60ms -b:a 24k -application voip -frame_duration 60
ff -i muzik.wav -c:a libvorbis -q:a 5 muzik.ogg
ff -i konusma.wav -c:a libvorbis -q:a 3 konusma.ogg
rm k.wav konusma.wav muzik.wav; ls -la
