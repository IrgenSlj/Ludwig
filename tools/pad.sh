#!/bin/sh
# Builds Ludwig Pad's module into apps/pad/pad.wasm, the second module, the pad with Ludwig's 2D drafting tools, into
# apps/pad/drafting.wasm, and the drafting tools' region work into apps/pad/analysis.wasm, which that page loads after
# first paint (none committed). Serve that folder over http to run them (Ludwig 2D: ?program=ludwig).
set -eu
cd "$(dirname "$0")/.."
out=target/wasm32-unknown-unknown/wasm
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
ls -l apps/pad/pad.wasm apps/pad/drafting.wasm apps/pad/analysis.wasm
