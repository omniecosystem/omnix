#!/usr/bin/env bash
# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail

example=$1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"

fetch() {
  curl --fail --silent --show-error --location --retry 3 --output "$1" "$2"
  echo "$3  $1" | shasum -a 256 --check
}

fetch runtime.tar.gz \
  https://github.com/DenisovAV/flutter_edge_ai/releases/download/native-v0.18.0-h/litertlm-macos_arm64.tar.gz \
  f95b27723324217f41a5b0b7aa04a24755e237f75b64ed37d852da8c249bfb67
tar -xzf runtime.tar.gz
export OMNIX_LITERTLM_LIBRARY="$PWD/libLiteRtLm.dylib"
xcrun lipo "$OMNIX_LITERTLM_LIBRARY" -verify_arch arm64
otool -L "$OMNIX_LITERTLM_LIBRARY"

fetch gemma.litertlm \
  https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/resolve/b3ca0d2f076785a8f4b2219ddbd2bdb99954eae1/gemma-4-E2B-it.litertlm \
  181938105e0eefd105961417e8da75903eacda102c4fce9ce90f50b97139a63c

OMNIX_LITERTLM_BACKEND=cpu "$example" "$PWD/gemma.litertlm" \
  'What is the capital of France? Reply with the city name only.' \
  'Which country is that city in? Reply with the country name only.' | tee result.txt
grep -Ei '^Turn 1: .*Paris' result.txt
grep -Ei '^Turn 2: .*France' result.txt
grep -F 'Conversation and engine released.' result.txt
