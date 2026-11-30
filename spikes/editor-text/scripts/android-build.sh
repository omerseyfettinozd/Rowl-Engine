#!/usr/bin/env bash
# APK. .NET android iş yükü gerekir (PR #25 ile aynı kopya: ~/.cache/k41-dotnet).
set -euo pipefail
cd "$(dirname "$0")/.."
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
DOTNET=${DOTNET:-$HOME/.cache/k41-dotnet/dotnet}
export DOTNET_ROOT=$(dirname "$DOTNET")
"$DOTNET" publish Android -c Release -p:AndroidSdkDirectory="$SDK" -p:JavaSdkDirectory="${JAVA_HOME:-$HOME/Android/jdk-21}" -o target/android --nologo -v q
ls -l target/android/com.rowl.k41text-Signed.apk
