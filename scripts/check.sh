#!/usr/bin/env bash
# Runs what CI runs: every part in the matrix of .github/workflows/ci.yml, read from that file, or the parts named.
#
#   scripts/check.sh
#   scripts/check.sh rust "linux program"
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

matrix() {
  nix shell --inputs-from . nixpkgs#yq-go --command yq -r ".jobs.part.strategy.matrix.include[] | $1" .github/workflows/ci.yml
}

names="$(matrix .name)"
if (($# == 0)); then mapfile -t parts <<<"$names"; else parts=("$@"); fi

[[ -z "$(git status --porcelain)" ]] || echo "note: CI does not see what is not committed." >&2
failed=()
for part in "${parts[@]}"; do
  script="$(PART="$part" matrix 'select(.name == strenv(PART)) | .run')"
  [[ -n "$script" ]] || { printf 'no part "%s"; the parts are:\n%s\n' "$part" "$names" >&2; exit 64; }
  echo "=== $part"
  nix develop --command bash -euo pipefail -c "$script" || failed+=("$part")
done

if ((${#failed[@]})); then
  printf 'failed: %s\n' "${failed[@]}" >&2
  exit 1
fi
echo "passed: ${parts[*]}"
