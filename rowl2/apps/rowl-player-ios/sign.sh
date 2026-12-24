#!/usr/bin/env bash
# Signs a game of `rowl-pack` on a Mac, with the account of the author:
#   sign.sh <game>-macos.zip "Developer ID Application: …"
#   sign.sh <game>-ios-unsigned.ipa "Apple Distribution: …" <file>.mobileprovision
# `security find-identity -v -p codesigning` tells the names. The signed game lies beside the
# other one. What has to follow (notarytool, App Store Connect) is in README.md.
set -euo pipefail
[ "$(uname -s)" = Darwin ] || { echo "signing needs a Mac" >&2; exit 2; }
[ $# -ge 2 ] || { sed -n '2,7s/^# \{0,1\}//p' "$0" >&2; exit 2; }
game=$(cd "$(dirname "$1")" && pwd)/$(basename "$1") who=$2 profile=${3:-}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
ditto -x -k "$game" "$work/game"
only() { # the one app of a folder
  [ $# -eq 1 ] && [ -d "$1" ] || { echo "there is no single app in it" >&2; exit 2; }
  app=$1
}
case $game in
  *-macos.zip)
    only "$work/game"/*.app
    codesign --force --options runtime --timestamp --sign "$who" "$app"
    codesign --verify --strict "$app"
    out=${game%.zip}-signed.zip
    ditto -c -k --keepParent "$app" "$out"
    ;;
  *-ios-unsigned.ipa)
    [ -f "$profile" ] || { echo "which .mobileprovision?" >&2; exit 2; }
    only "$work/game/Payload"/*.app
    info=$app/Info.plist
    cp "$profile" "$app/embedded.mobileprovision"
    security cms -D -i "$profile" > "$work/profile.plist"
    plutil -extract Entitlements xml1 -o "$work/rights.plist" "$work/profile.plist"
    # A profile can be for many games; the signature has to name this one.
    id=$(plutil -extract CFBundleIdentifier raw -o - "$info")
    allowed=$(plutil -extract application-identifier raw -o - "$work/rights.plist")
    team=${allowed%%.*}
    case $team.$id in
      $allowed) plutil -replace application-identifier -string "$team.$id" "$work/rights.plist" ;;
      *) echo "the profile is for $allowed, the game is $team.$id" >&2; exit 2 ;;
    esac
    # The store takes icons only in a catalog, and wants to know what the game was made with.
    if [ -f "$app/AppIcon1024.png" ]; then
      icons=$work/Icons.xcassets/AppIcon.appiconset
      mkdir -p "$icons"
      mv "$app/AppIcon1024.png" "$icons/"
      echo '{"info":{"author":"xcode","version":1}}' > "$work/Icons.xcassets/Contents.json"
      echo '{"images":[{"filename":"AppIcon1024.png","idiom":"universal","platform":"ios","size":"1024x1024"}],"info":{"author":"xcode","version":1}}' \
        > "$icons/Contents.json"
      xcrun actool "$work/Icons.xcassets" --compile "$app" --platform iphoneos \
        --target-device iphone --target-device ipad --minimum-deployment-target 15.0 --app-icon AppIcon \
        --output-partial-info-plist "$work/icons.plist"
      plutil -remove CFBundleIcons "$info"
      plutil -remove CFBundleIcons~ipad "$info"
      /usr/libexec/PlistBuddy -c "Merge $work/icons.plist" "$info"
    fi
    sdk=$(xcrun --sdk iphoneos --show-sdk-version)
    build=$(xcrun --sdk iphoneos --show-sdk-build-version)
    xcode=$(xcodebuild -version)
    number=$(echo "$xcode" | awk 'NR == 1 { split($2, part, "."); printf "%02d%d%d", part[1], part[2], part[3] }')
    put() { plutil -replace "$1" -string "$2" "$info"; }
    put DTPlatformName iphoneos
    put DTPlatformVersion "$sdk"
    put DTPlatformBuild "$build"
    put DTSDKName "iphoneos$sdk"
    put DTSDKBuild "$build"
    put DTXcode "$number"
    put DTXcodeBuild "$(echo "$xcode" | awk 'NR == 2 { print $3 }')"
    put DTCompiler com.apple.compilers.llvm.clang.1_0
    put BuildMachineOSBuild "$(sw_vers -buildVersion)"
    codesign --force --sign "$who" --entitlements "$work/rights.plist" --generate-entitlement-der "$app"
    codesign --verify --strict "$app"
    out=${game%-unsigned.ipa}.ipa
    rm -f "$out"
    (cd "$work/game" && zip -qry -n .rowlpkg "$out" Payload)
    ;;
  *) echo "neither a -macos.zip nor an -ios-unsigned.ipa" >&2; exit 2 ;;
esac
echo "$out"
