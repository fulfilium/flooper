#!/usr/bin/env bash
# Times a block of all 88 keys as one circuit in node, in each of the named checkouts in turns, in the dev shell. Each
# checkout needs `scripts/keys-built.sh`. With none named, this one.
#
#   nix develop --command scripts/keys-node.sh                       this checkout
#   nix develop --command scripts/keys-node.sh ../before .           another one beside it (ROUNDS=4)
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
(($#)) || set -- "$here"
tree="$(mktemp -d "${TMPDIR:-/tmp}/flooper-keys.XXXXXX")"
built=()
for checkout in "$@"; do
  to="$tree/${#built[@]}"
  mkdir "$to"
  "$checkout/scripts/keys-built.sh" "$to"
  built+=("$to")
  echo "$to is built from $(realpath "$checkout") at $(git -C "$checkout" describe --always --dirty)"
done
esbuild "$here/web/e2e/keys/node.ts" --bundle --platform=node --format=esm --target=es2022 --log-level=warning \
  --outfile="$tree/node.mjs"
node "$tree/node.mjs" "${built[@]}"
