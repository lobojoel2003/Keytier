#!/usr/bin/env bash
# Build the WebAssembly engine for the browser demo into app/public/wasm.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p keytier-wasm --target wasm32-unknown-unknown --release
wasm-bindgen --target web --no-typescript --out-dir app/public/wasm \
  target/wasm32-unknown-unknown/release/keytier_wasm.wasm
ls -lh app/public/wasm
