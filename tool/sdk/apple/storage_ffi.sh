#!/usr/bin/env bash
# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail

case "$1" in
  all) targets=(macos-arm64 ios-sim-arm64 ios-arm64) ;;
  macos-arm64|ios-sim-arm64|ios-arm64) targets=("$1") ;;
  *) echo "Unknown Apple target: $1" >&2; exit 2 ;;
esac
case "$2" in
  sqlite) engines=(sqlite) ;;
  both) engines=(sqlite qdrant) ;;
  *) echo "Unknown engine choice: $2" >&2; exit 2 ;;
esac
root=$3
test "$(uname -m)" = arm64
mkdir -p "$root"
if [[ "${NATIVE_CACHE_HIT:-}" != true ]]; then
  channel=$(awk -F'"' '/^channel = / {print $2}' modules/storage/dart-api/rust/rust-toolchain.toml)
  triples=$(cd tool/sdk/dart && python -B -c '
from build_bridges import TRIPLES
import sys
print(",".join(TRIPLES[t] for t in sys.argv[1:]))' "${targets[@]}")
  rustup toolchain install "$channel" --profile minimal --target "$triples"
  export CARGO_TARGET_DIR="$root/target"
fi

for target in "${targets[@]}"; do
  echo "::group::Build $target ($2)"
  work="$root/$target"
  for engine in "${engines[@]}"; do
    if [[ "${NATIVE_CACHE_HIT:-}" == true ]]; then
      test -s "$work/inputs/$target/$engine/sha256"
    else
      python -B tool/sdk/dart/storage_ffi.py "$target" "$work/inputs" --engine "$engine"
    fi
  done
  python -B tool/sdk/dart/storage_ffi.py stage "$work/inputs" --output "$work/candidate"
  echo "::endgroup::"
  bash tool/sdk/apple/verify_storage.sh "$target" "$work/candidate" "$2"
  result="Integration tests passed"
  if [[ "$target" == ios-arm64 ]]; then result="Unsigned build and framework checks passed"; fi
  echo "$target ($2) — $result" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
done
