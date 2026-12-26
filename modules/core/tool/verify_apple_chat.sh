#!/usr/bin/env bash
# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail

target=$1
profile=$2
example="$profile/examples/litertlm_chat"
test -x "$example"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"

fetch() {
  curl --fail --silent --show-error --location --retry 3 --output "$1" "$2"
  echo "$3  $1" | shasum -a 256 --check
}

case "$target" in
  aarch64-apple-darwin)
    # Exercise Cargo's default lookup from an unrelated working directory.
    unset OMNIX_LITERTLM_LIBRARY
    export OMNIX_LITERTLM_BACKEND=cpu
    command=("$example")
    contents="$work/Probe.app/Contents"
    runtime="$profile/examples"
    binary="$contents/MacOS/local_chat"
    local_chat=("$binary")
    ;;
  aarch64-apple-ios-sim)
    # Run an iOS executable under CoreSimulator. This checks the Rust API
    # with a host-supplied library before app embedding and signing.
    xcrun vtool -show-build "$example" | grep -E 'platform +IOSSIMULATOR[[:space:]]*$'
    simulator=$(xcrun simctl list devices available -j | python3 -c '
import json, sys
devices = json.load(sys.stdin)["devices"]
print(next(d["udid"] for runtime in reversed(list(devices)) if ".iOS-" in runtime
           for d in devices[runtime] if d["name"].startswith("iPhone")))')
    xcrun simctl bootstatus "$simulator" -b
    export SIMCTL_CHILD_OMNIX_LITERTLM_BACKEND=cpu
    export SIMCTL_CHILD_OMNIX_LITERTLM_LIBRARY="$profile/omnix-ios-runtime/libLiteRtLm.dylib"
    export SIMCTL_CHILD_OMNIX_LITERTLM_CACHE_DIR="$work"
    command=(xcrun simctl spawn "$simulator" "$example")
    contents="$work/Probe.app"
    runtime="$profile/omnix-ios-runtime"
    binary="$contents/local_chat"
    local_chat=(xcrun simctl spawn "$simulator" "$binary")
    ;;
  *) echo "Unsupported chat target: $target" >&2; exit 1 ;;
esac

fetch gemma.litertlm \
  https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/resolve/b3ca0d2f076785a8f4b2219ddbd2bdb99954eae1/gemma-4-E2B-it.litertlm \
  181938105e0eefd105961417e8da75903eacda102c4fce9ce90f50b97139a63c

"${command[@]}" "$PWD/gemma.litertlm" \
  'What is the capital of France? Reply with the city name only.' \
  'Which country is that city in? Reply with the country name only.' | tee result.txt
grep -F 'Selected backend: Cpu' result.txt
grep -Ei '^Turn 1: .*Paris' result.txt
grep -Ei '^Turn 2: .*France' result.txt
grep -F 'Conversation and engine released.' result.txt

# Exercise app-relative lookup with the original @loader_path dependency.
# This directory fixture does not test framework rewriting or signing.
framework="$contents/Frameworks/LiteRtLm.framework"
mkdir -p "$framework" "$(dirname "$binary")"
cp "$profile/examples/local_chat" "$binary"
cp "$runtime/libLiteRtLm.dylib" "$framework/LiteRtLm"
cp "$runtime/libGemmaModelConstraintProvider.dylib" "$framework/"
unset SIMCTL_CHILD_OMNIX_LITERTLM_LIBRARY
"${local_chat[@]}" "$PWD/gemma.litertlm" \
  'What is the capital of France? Reply with the city name only.' | tee local.txt
grep -Ei '^Turn 1: .*Paris' local.txt
grep -F 'Conversation and engine released.' local.txt
