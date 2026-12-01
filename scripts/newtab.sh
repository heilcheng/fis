#!/bin/sh
# Bundle the new-tab scene into src/newtab.js, which the Rust build embeds.
set -eu
cd "$(dirname "$0")/.."
bun=$(command -v bun || echo "$HOME/.bun/bin/bun")
"$bun" build packaging/newtab/main.ts --minify --target=browser --outfile=src/newtab.js
