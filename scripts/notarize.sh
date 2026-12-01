#!/bin/sh
set -eu
: "${SIGN_IDENTITY:?Set your Developer ID Application identity}"
: "${NOTARY_PROFILE:?Set the name of your notarytool Keychain profile}"
case "$SIGN_IDENTITY" in "Developer ID Application:"*) ;; *) echo "A Developer ID Application identity is required" >&2; exit 2;; esac
cd "$(dirname "$0")/.."
scripts/build.sh
image="target/fis.dmg"
# Use a fresh filename to preserve earlier distribution artifacts.
if [ -e "$image" ]; then echo "Destination already exists: $image" >&2; exit 1; fi
hdiutil create -volname "fis" -srcfolder "target/fis.app" -format UDZO "$image"
codesign --sign "$SIGN_IDENTITY" --timestamp "$image"
xcrun notarytool submit "$image" --keychain-profile "$NOTARY_PROFILE" --wait
xcrun stapler staple "$image"
xcrun stapler validate "$image"
