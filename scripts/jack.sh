#!/usr/bin/env bash
# Runs the looper at two servers that answer JACK programs, jackd and PipeWire, each with a sound card that is not there. It
# says how late each one is and how many blocks came too late.
#
#   scripts/jack.sh            inside `nix develop`
set -euo pipefail
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"

# What the program is built with, of the same nixpkgs.
of() { nix build --no-link --print-out-paths --inputs-from . "nixpkgs#$1"; }
jack=$(of jack2)
pipewire=$(of pipewire.out)
answers=$(of pipewire.jack)

XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_RUNTIME_DIR
# One name for every run: a jackd that is killed keeps its place among the eight names, until one of the same name starts.
export JACK_DEFAULT_SERVER=flooper-test

# The library, how many samples the server says a layer is late, and the server.
run() {
  echo "== $3"
  PATH=$pipewire/bin:$PATH LD_LIBRARY_PATH=$1/lib FLOOPER_JACK_LATE=$2 FLOOPER_JACK_SERVER=$3 \
    cargo test --locked -p flooper-linux --lib a_server -- --ignored --nocapture
}
# One block in and two out.
run "$jack" 768 "$jack/bin/jackd -r -d dummy -r 48000 -p 256"
# Its card that is not there is never late.
run "$answers" 0 "$pipewire/bin/pipewire -c $PWD/scripts/null-card.conf"
