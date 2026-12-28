#!/usr/bin/env bash
# Runs what CI runs, part by part, from the list in .github/workflows/ci.yml: every part, or the named ones.
#
#   scripts/check.sh                           every part
#   scripts/check.sh rust "linux program"      the named parts
set -euo pipefail
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
exec nix run .#check -- "$@"
