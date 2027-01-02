#!/usr/bin/env bash
# Plays the browser scenes of web/e2e/ on the built page, in the dev shell.
#
#   nix develop --command scripts/scene.sh            what CI plays: the laws of the same samples, the strings under the hands, a loop the whole way, the page of one key, and the page to try many circles
#   nix develop --command scripts/scene.sh minute     a minute of play, and what the page measured
#   nix develop --command scripts/scene.sh late       the longest audio block when presses arrive late
#   nix develop --command scripts/scene.sh keys       a block of all 88 keys as one circuit on the audio thread, beside the looper's strings, in turns (ROUNDS=5)
#
# The harness is Prosopon's ($PROSOPON), of the revision that the page is built with. The scenes are checked and bundled
# beside it, in a new directory. $PROSOPON_E2E_SHOTS names where the pictures go. The microphone is a file.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
(($#)) || set -- stepped strings hands play string circles

tree="$(mktemp -d "${TMPDIR:-/tmp}/flooper-scene.XXXXXX")"
mkdir "$tree/site"
cp -r --no-preserve=mode "$PROSOPON/web/harness" web/e2e "$tree/"
cp --no-preserve=mode "$PROSOPON/web/tsconfig.json" "$tree/"
mkdir "$tree/string"
cp web/string/player.ts "$tree/string/"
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
# All keys as one circuit, and the looper's strings beside it.
if [[ " $* " == *" keys "* ]]; then
  mkdir "$tree/site/keys"
  scripts/keys-built.sh "$tree/site/keys"
fi
export FLOOPER_SITE="$tree/site"

scenes=("${@/#/$tree/e2e/}")
esbuild "${scenes[@]/%/.test.ts}" --bundle --platform=node --format=esm --target=es2022 --log-level=warning \
  --outdir="$tree/scenes" --out-extension:.js=.mjs
# One at a time: each measures a clock.
node --test --test-concurrency=1 "$tree"/scenes/*.mjs
