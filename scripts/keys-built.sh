#!/usr/bin/env bash
# Builds what plays all 88 keys as one circuit into the directory of the first argument, out of the checkout that this
# script stands in: for `scripts/scene.sh keys` and `scripts/keys-node.sh`.
set -euo pipefail
to="$(realpath "$1")"
cd "$(dirname "${BASH_SOURCE[0]}")/.."
cp web/e2e/keys/{index.html,isolated.js} "$to/"
esbuild web/e2e/keys/{worklet,works}.ts --bundle --format=esm --target=es2022 --log-level=warning --outdir="$to"
cargo run --locked --quiet --release -p strings --example circuit "$to"
cargo build --locked --quiet --profile wasm-release --target wasm32-unknown-unknown -p strings --example looper --example tuner
cp target/wasm32-unknown-unknown/wasm-release/examples/{looper,tuner}.wasm "$to/"
