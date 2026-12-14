#!/bin/sh
# Builds Ludwig Pad's module into apps/pad/pad.wasm and the second module, the pad with Ludwig's 2D drafting tools,
# into apps/pad/drafting.wasm (neither committed). Serve that folder over http to run them (drafting: ?tools=drafting).
set -eu
cd "$(dirname "$0")/.."
out=target/wasm32-unknown-unknown/wasm/ludwig_sketchbook_web.wasm
# The wasm profile strips debug info, so the linker can remove padding from relocated LEB encodings.
build() {
  cargo rustc -p ludwig-sketchbook-web --target wasm32-unknown-unknown --profile wasm --locked "$@" -- -C link-arg=--compress-relocations
}
build
cp "$out" apps/pad/pad.wasm
build --features drafting
cp "$out" apps/pad/drafting.wasm
ls -l apps/pad/pad.wasm apps/pad/drafting.wasm
