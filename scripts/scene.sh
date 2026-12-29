#!/usr/bin/env bash
# Plays the browser scenes of web/e2e/ on the built page, in the dev shell.
#
#   nix develop --command scripts/scene.sh            what CI plays: the laws of the same samples, the strings under the hands, a loop the whole way, and the page of one string
#   nix develop --command scripts/scene.sh minute     a minute of play, and what the page measured
#   nix develop --command scripts/scene.sh late       the longest audio block when presses arrive late
#
# The harness is Prosopon's ($PROSOPON), of the revision that the page is built with. The scenes are checked and bundled
# beside it, in a new directory. $PROSOPON_E2E_SHOTS names where the pictures go. The microphone is a file.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
(($#)) || set -- stepped strings hands play string

tree="$(mktemp -d "${TMPDIR:-/tmp}/flooper-scene.XXXXXX")"
mkdir "$tree/site"
cp -r --no-preserve=mode "$PROSOPON/web/harness" "$PROSOPON/web/src" web/e2e "$tree/"
mkdir -p "$tree/src/wire/generated"
cp --no-preserve=mode "$(nix build "$PROSOPON#prosopon-ts" --no-link --print-out-paths)"/*.ts "$tree/src/wire/generated/"
cp --no-preserve=mode "$PROSOPON/web/tsconfig.json" "$tree/"
tsc -p "$tree"

# The page as it is served, and beside it what the stepped driver makes of a microphone and some decisions.
site="$(nix build .#default --no-link --print-out-paths)"
cp -r --no-preserve=mode "$site/." "$tree/site/"
mkdir "$tree/site/stepped"
cargo run --locked --quiet -p flooper --example stepped "$tree/site/stepped"
# The strings as a module, and what they make on this machine.
mkdir "$tree/site/strings"
cargo run --locked --quiet --release -p strings --example bits "$tree/site/strings/hard.bits"
cargo build --locked --quiet --profile wasm-release --target wasm32-unknown-unknown -p strings --example browser
cp target/wasm32-unknown-unknown/wasm-release/examples/browser.wasm "$tree/site/strings/"
export FLOOPER_SITE="$tree/site"

scenes=("${@/#/$tree/e2e/}")
esbuild "${scenes[@]/%/.test.ts}" --bundle --platform=node --format=esm --target=es2022 --log-level=warning \
  --outdir="$tree/scenes" --out-extension:.js=.mjs
# One at a time: each measures a clock.
node --test --test-concurrency=1 "$tree"/scenes/*.mjs
