#!/bin/sh
# Builds Ludwig Pad's module into apps/pad/pad.wasm and the second module, the pad with Ludwig's 2D drafting tools,
# into apps/pad/drafting.wasm (neither committed). Serve that folder over http to run them (drafting: ?tools=drafting).
set -eu
cd "$(dirname "$0")/.."
out=target/wasm32-unknown-unknown/wasm/ludwig_sketchbook_web.wasm
cargo build -p ludwig-sketchbook-web --target wasm32-unknown-unknown --profile wasm --locked
cp "$out" apps/pad/pad.wasm
cargo build -p ludwig-sketchbook-web --target wasm32-unknown-unknown --profile wasm --locked --features drafting
cp "$out" apps/pad/drafting.wasm
ls -l apps/pad/pad.wasm apps/pad/drafting.wasm
