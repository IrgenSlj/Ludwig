#!/bin/sh
# Builds the page's module, the sketchbook with the drafting tools, into apps/pad/drafting.wasm, and the drafting tools'
# region work into apps/pad/analysis.wasm, which the page loads after first paint, as it does
# what chalk leaves, apps/pad/paint.wasm. What writes a sheet as SVG, PDF or DXF
# goes into apps/pad/files.wasm, loaded after first paint too, and the solids of 3D into apps/pad/solid.wasm, loaded when 3D
# is first opened. None is committed. Serve that folder over http to run them.
set -eu
cd "$(dirname "$0")/.."
out=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/wasm
# The wasm profile strips debug info, so the linker can remove padding from relocated LEB encodings. One call for all five:
# cargo builds what they share once and the modules side by side, the same bytes as one by one in 23 s and not 30 (V459).
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=--compress-relocations"
cargo build --target wasm32-unknown-unknown --profile wasm --locked \
  -p ludwig-sketchbook-web -p ludwig-analysis-web -p ludwig-paint-web -p ludwig-files-web -p ludwig-solid-web
cp "$out/ludwig_sketchbook_web.wasm" apps/pad/drafting.wasm
cp "$out/ludwig_analysis_web.wasm" apps/pad/analysis.wasm
cp "$out/ludwig_paint_web.wasm" apps/pad/paint.wasm
cp "$out/ludwig_files_web.wasm" apps/pad/files.wasm
cp "$out/ludwig_solid_web.wasm" apps/pad/solid.wasm
ls -l apps/pad/drafting.wasm apps/pad/analysis.wasm apps/pad/paint.wasm apps/pad/files.wasm apps/pad/solid.wasm
