#!/usr/bin/env bash
set -euo pipefail

cargo build --target wasm32-unknown-unknown --release -p jobseekr-wasm
mkdir -p frontend/src/wasm
wasm-bindgen --target web --out-dir frontend/src/wasm target/wasm32-unknown-unknown/release/jobseekr_wasm.wasm
