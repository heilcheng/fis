#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null; then
    export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"
fi
# FIS_LAB=1 scripts/build.sh keeps the measurement modes and debug switches.
cargo build --locked --release ${FIS_LAB:+--features lab}
bundle="target/fis.app"
mkdir -p "$bundle/Contents/MacOS"
cp target/aarch64-apple-darwin/release/fis "$bundle/Contents/MacOS/"
cp packaging/Info.plist "$bundle/Contents/"
mkdir -p "$bundle/Contents/Resources"
cp packaging/fis.icns "$bundle/Contents/Resources/"
cp scripts/fis-mcp.py scripts/fis-agent-runner.py "$bundle/Contents/Resources/"
codesign --force --options runtime --entitlements packaging/entitlements.plist --sign "${SIGN_IDENTITY:--}" "$bundle"
codesign --verify --strict --verbose=2 "$bundle"
