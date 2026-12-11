#!/usr/bin/env bash
# Temiz ve artımlı (tek dosya değişimi) derleme süreleri. Çıktı: results/build-time.txt
set -euo pipefail
cd "$(dirname "$0")/.."
export MSBuildEnableWorkloadResolver=false CARGO_TARGET_DIR="$PWD/target/clean-timing"
OUT=results/build-time.txt; : > $OUT
t() { local name=$1; shift; local s=$(date +%s.%N); "$@" >/dev/null 2>&1; echo "$name: $(awk -v a="$s" -v b="$(date +%s.%N)" 'BEGIN{printf "%.1f", b-a}') sn" | tee -a $OUT; }
cat /proc/loadavg | tee -a $OUT
cargo clean -q
t "egui temiz release" cargo build --release -p egui-app
sed -i 's/Rowl mini editör (egui)/Rowl mini editör (egui) /' egui-app/src/lib.rs
t "egui artımlı release (tek dosya)" cargo build --release -p egui-app
sed -i 's/Rowl mini editör (egui) /Rowl mini editör (egui)/' egui-app/src/lib.rs
t "egui temiz debug" cargo build -p egui-app
echo "// t" >> egui-app/src/lib.rs
t "egui artımlı debug (tek dosya)" cargo build -p egui-app
sed -i '$ d' egui-app/src/lib.rs
cargo clean -q
t "native (köprü) temiz release" cargo build --release -p native
dotnet clean avalonia/Desktop -c Release --nologo -v q >/dev/null
rm -rf -- "$PWD/avalonia/Editor/obj/Release" "$PWD/avalonia/Desktop/obj/Release"
t "Avalonia C# temiz Release (paketler önbellekte)" dotnet build avalonia/Desktop -c Release --no-incremental --nologo -v q
echo "// t" >> avalonia/Editor/Panels.cs
t "Avalonia artımlı Release (tek dosya)" dotnet build avalonia/Desktop -c Release --nologo -v q
sed -i '$ d' avalonia/Editor/Panels.cs
t "Avalonia NativeAOT publish" dotnet publish avalonia/Desktop -c Release -r linux-x64 --self-contained -p:PublishAot=true -o target/clean-timing/aot --nologo -v q
cat /proc/loadavg | tee -a $OUT
