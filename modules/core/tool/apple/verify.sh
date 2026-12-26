#!/usr/bin/env bash
# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail

target=$1
work=${2:-$(mktemp -d)}
case "$target" in
  macos-arm64) host=macos; triple=aarch64-apple-darwin ;;
  ios-sim-arm64) host=ios; triple=aarch64-apple-ios-sim ;;
  ios-arm64) host=ios; triple=aarch64-apple-ios ;;
  *) exit 1 ;;
esac

sdk="$work/omnix_core"
if [[ $# -eq 2 ]]; then
  # Release qualification uses the same bytes as package assembly.
  test -f "$sdk/native/manifest.json"
  ln -s "$work/omnix_core-assets" "$work/mirror"
else
  # Compile the bridge once against this checkout, outside the consumer build.
  mkdir -p "$sdk" "$work/mirror"
  git archive HEAD:modules/core/dart-api | tar -x -C "$sdk"
  (
    cd modules/core/dart-api/rust
    channel=$(awk -F'"' '/^channel = / {print $2}' rust-toolchain.toml)
    rustup toolchain install "$channel" --profile minimal --target "$triple"
    # Match the iOS runtime minimum and request modern Mach-O platform metadata.
    if [[ "$host" == ios ]]; then export IPHONEOS_DEPLOYMENT_TARGET=13.0; fi
    OMNIX_CORE_LITERTLM_HOST_PACKAGING=1 cargo +"$channel" build --locked \
      --target "$triple" --target-dir "$work/build" --features litertlm --lib
  )
  bridge="$target-litertlm-libomnix_core_bridge.dylib"
  cp "$work/build/$triple/debug/libomnix_core_bridge.dylib" "$work/mirror/$bridge"
  digest=$(shasum -a 256 "$work/mirror/$bridge" | awk '{print $1}')
  version=$(awk '/^version:/ {print $2}' "$sdk/pubspec.yaml")
  mkdir -p "$sdk/native"
  cat > "$sdk/native/manifest.json" <<EOF
{"schema":2,"package":"omnix_core","version":"$version","sha256":{"$target/litertlm":"$digest"}}
EOF
fi
archive="litertlm-${target//-/_}.tar.gz"
curl -fsSL --retry 3 -o "$work/mirror/$archive" \
  "https://github.com/DenisovAV/flutter_edge_ai/releases/download/native-v0.18.0-h/$archive"

flutter create --no-pub --platforms="$host" "$work/core_probe"
mkdir -p "$work/core_probe/integration_test"
cp modules/core/tool/apple/chat_test.dart "$work/core_probe/integration_test/"
cp modules/core/tool/apple/probe.yaml "$work/core_probe/pubspec.yaml"
cd "$work/core_probe"
flutter pub get
if [[ "$target" == ios-arm64 ]]; then
  # Only the simulator and Mac run inference.
  touch gemma.litertlm
  flutter build ios --release --no-codesign --target integration_test/chat_test.dart
  frameworks=build/ios/iphoneos/Runner.app/Frameworks
  for name in omnix_core_bridge LiteRtLm GemmaModelConstraintProvider; do
    file="$frameworks/$name.framework/$name"
    echo "Inspecting $file"
    test -f "$file" || { ls -la "$frameworks"; exit 1; }
    xcrun lipo "$file" -verify_arch arm64
    xcrun vtool -show-build "$file" | tee "$work/$name.build"
    grep -Eq 'platform[[:space:]]+IOS[[:space:]]*$' "$work/$name.build" || {
      echo "Expected iOS device platform metadata for $name" >&2
      exit 1
    }
  done
  otool -L "$frameworks/LiteRtLm.framework/LiteRtLm" | tee "$work/dependencies"
  grep -F 'GemmaModelConstraintProvider.framework/' "$work/dependencies"
  exit 0
fi
curl -fsSL --retry 3 -o gemma.litertlm \
  https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/resolve/b3ca0d2f076785a8f4b2219ddbd2bdb99954eae1/gemma-4-E2B-it.litertlm
echo '181938105e0eefd105961417e8da75903eacda102c4fce9ce90f50b97139a63c  gemma.litertlm' | shasum -a 256 --check
device=macos
if [[ "$host" == ios ]]; then
  device=$(xcrun simctl list devices available -j | python3 -c '
import json, sys
devices = json.load(sys.stdin)["devices"]
print(next(d["udid"] for runtime in reversed(list(devices)) if ".iOS-" in runtime
           for d in devices[runtime] if d["name"].startswith("iPhone")))')
  xcrun simctl bootstatus "$device" -b
fi
flutter test integration_test/chat_test.dart -d "$device" -r expanded
