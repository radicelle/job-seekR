$ErrorActionPreference = "Stop"

Write-Host "Building jobseekr-wasm for wasm32-unknown-unknown..."
cargo build --target wasm32-unknown-unknown --release -p jobseekr-wasm
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$OutDir = Join-Path $PSScriptRoot "..\frontend\src\wasm"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Write-Host "Generating JS/TS bindings with wasm-bindgen..."
wasm-bindgen --target web --out-dir $OutDir "target\wasm32-unknown-unknown\release\jobseekr_wasm.wasm"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "WASM build complete -> $OutDir"
