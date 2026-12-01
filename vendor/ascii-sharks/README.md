# ascii-sharks (vendored)

Source: https://github.com/stackedlol/ascii-sharks, MIT licence (see LICENSE). The commit
is recorded in COMMIT.

fis draws its new-tab scene with this engine. Three options were added to `src/engine.ts`,
each marked with an `fis:` comment: `speed` scales simulation time, `fps` caps drawn
frames, and `maxDpr` caps the canvas pixel ratio. The React wrapper was left out. In `src/renderer.ts` the
dark palette was recoloured to fis's ink, mist, amber and frost, also marked `fis:`.

`scripts/newtab.sh` bundles it with `packaging/newtab/main.ts` into `src/newtab.js`.
