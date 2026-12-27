#!/bin/sh
# Builds the page's module, the sketchbook with Ludwig's 2D drafting tools, into apps/pad/drafting.wasm, and the drafting
# tools' region work into apps/pad/analysis.wasm, which the page loads after first paint. apps/pad/pad.wasm is the sketchbook
# alone: only the checks run it, so that a sketch pad of its own stays possible. What writes a sheet as SVG, PDF or DXF goes into apps/pad/files.wasm, loaded after first paint too, and
# the solids of 3D into apps/pad/solid.wasm, loaded when 3D is first opened. None is committed. Serve
# that folder over http to run them.
set -eu
cd "$(dirname "$0")/.."
out=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/wasm
# The wasm profile strips debug info, so the linker can remove padding from relocated LEB encodings.
build() {
  cargo rustc --target wasm32-unknown-unknown --profile wasm --locked "$@" -- -C link-arg=--compress-relocations
}
build -p ludwig-sketchbook-web
cp "$out/ludwig_sketchbook_web.wasm" apps/pad/pad.wasm
build -p ludwig-sketchbook-web --features drafting
cp "$out/ludwig_sketchbook_web.wasm" apps/pad/drafting.wasm
build -p ludwig-analysis-web
cp "$out/ludwig_analysis_web.wasm" apps/pad/analysis.wasm
build -p ludwig-files-web
cp "$out/ludwig_files_web.wasm" apps/pad/files.wasm
build -p ludwig-solid-web
cp "$out/ludwig_solid_web.wasm" apps/pad/solid.wasm
ls -l apps/pad/pad.wasm apps/pad/drafting.wasm apps/pad/analysis.wasm apps/pad/files.wasm apps/pad/solid.wasm
