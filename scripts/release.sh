#!/bin/sh
# Package an ad-hoc signed release without an Apple Developer ID: a zip made with
# ditto and a SHA256SUMS file beside it, in target/release-<version>/. It builds the
# normal (not lab) app, checks the signature, and never touches the bundle after
# signing. Uploading to GitHub Releases and updating the Homebrew tap stay manual.
# See docs/research/distribution.md.
set -eu
cd "$(dirname "$0")/.."
version=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" packaging/Info.plist)
out="target/release-$version"
if [ -e "$out" ]; then echo "Already packaged: $out" >&2; exit 1; fi
unset FIS_LAB
scripts/build.sh
codesign --verify --deep --strict --verbose=2 target/fis.app
mkdir -p "$out"
zip="fis-$version-arm64.zip"
ditto -c -k --sequesterRsrc --keepParent target/fis.app "$out/$zip"
(cd "$out" && shasum -a 256 "$zip" > SHA256SUMS)
cat "$out/SHA256SUMS"
echo "Cask sha256: $(cut -d' ' -f1 "$out/SHA256SUMS")"
