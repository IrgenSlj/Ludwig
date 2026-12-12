#!/bin/sh
# Builds the sketchpad module into apps/sketchpad/ (not committed). Serve that folder over http to run it.
set -eu
cd "$(dirname "$0")/.."
cargo build -p ludwig-sketchbook-web --target wasm32-unknown-unknown --profile wasm --locked
cp target/wasm32-unknown-unknown/wasm/ludwig_sketchbook_web.wasm apps/sketchpad/sketchpad.wasm
ls -l apps/sketchpad/sketchpad.wasm
