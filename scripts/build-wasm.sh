#!/usr/bin/env bash
# Builds the view engine for Node (scripts) and for the browser (the app).
set -euo pipefail
cd "$(dirname "$0")/.."
wasm-pack build crates/multiverse-wasm --release --target nodejs --out-dir pkg-node --no-pack
wasm-pack build crates/multiverse-wasm --release --target web --out-dir pkg-web --no-pack
if [ -d ui/src ]; then
  mkdir -p ui/src/wasm
  cp crates/multiverse-wasm/pkg-web/multiverse_wasm* ui/src/wasm/
  # the app fetches the binary from /wasm/
  mkdir -p ui/public/wasm
  cp crates/multiverse-wasm/pkg-web/multiverse_wasm_bg.wasm ui/public/wasm/
fi
ls -la crates/multiverse-wasm/pkg-node/*.wasm
