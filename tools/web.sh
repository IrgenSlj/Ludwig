#!/bin/sh
# Builds Ludwig's engine for the browser into apps/web/ludwig.wasm (not committed): the preview's routes on the test
# kernel, for the public test site only (DECISIONS "Ludwig on the test site runs on the test kernel").
set -eu
cd "$(dirname "$0")/.."
cargo build -p ludwig-preview-web --target wasm32-unknown-unknown --profile web --locked
cp target/wasm32-unknown-unknown/web/ludwig_preview_web.wasm apps/web/ludwig.wasm
ls -l apps/web/ludwig.wasm
