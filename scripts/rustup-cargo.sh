#!/usr/bin/env bash
# Run rustup's cargo for a cross build: rustup-cargo.sh TARGET... [-- CARGO_ARGS...]
#
# Only rustup ships the Android and wasm32 targets: the Guix rust of the direnv
# environment has none, and it prepends its own cargo to PATH, so the rustup cargo
# proxy next to `rustup` is called by path.
set -euo pipefail

CROSS_TARGETS=()
while [[ $# -gt 0 && "$1" != "--" ]]; do
  CROSS_TARGETS+=("$1")
  shift
done
[[ "${1:-}" == "--" ]] && shift

RUSTUP="$(command -v rustup || true)"
if [[ -z "$RUSTUP" ]]; then
  echo "cross builds need rustup stable: install it, then rustup target add ${CROSS_TARGETS[*]}" >&2
  exit 2
fi
INSTALLED=$'\n'"$("$RUSTUP" target list --installed)"$'\n'
for target in "${CROSS_TARGETS[@]}"; do
  if [[ "$INSTALLED" != *$'\n'"$target"$'\n'* ]]; then
    echo "rustup is missing the $target target: rustup target add $target" >&2
    exit 2
  fi
done
# cargo resolves `rustc` through PATH too, where the direnv environment lists its own
# first, so the toolchain's rustc is pinned explicitly.
export RUSTC="$("$RUSTUP" which rustc)"
exec "${RUSTUP%/*}/cargo" "$@"
