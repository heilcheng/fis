#!/bin/sh
set -eu
sw_vers
uname -m
sysctl -n machdep.cpu.brand_string hw.memsize
xcrun --show-sdk-version
for app in Safari "Google Chrome" "Brave Browser" "Microsoft Edge" Orion; do
    plist="/Applications/$app.app/Contents/Info.plist"
    if test -f "$plist"; then
        version=$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$plist")
        echo "$app $version"
    else
        echo "$app missing from /Applications"
    fi
done
file 'target/fis.app/Contents/MacOS/fis'
codesign --verify --strict --verbose=2 'target/fis.app'
codesign -d --entitlements :- 'target/fis.app'
