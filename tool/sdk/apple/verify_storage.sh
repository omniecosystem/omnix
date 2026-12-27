#!/usr/bin/env bash
# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail

target=$1
work=$2
mode=${3:-bridge}
case "$target" in
  macos-arm64) platform=MACOS; host=macos ;;
  ios-sim-arm64) platform=IOSSIMULATOR; host=ios ;;
  ios-arm64) platform=IOS; host=ios ;;
  *) echo "Unexpected Apple target $target" >&2; exit 1 ;;
esac

verify_binary() {
  xcrun lipo "$1" -verify_arch arm64
  xcrun vtool -show-build "$1" | grep -E "platform +$platform[[:space:]]*$"
}

case "$mode" in
  bridge) libraries=(omnix_storage_bridge) ;;
  sqlite) libraries=(omnix_storage_c) ;;
  both) libraries=(omnix_storage_c omnix_vector_c) ;;
  *) echo "Unknown Storage mode: $mode" >&2; exit 2 ;;
esac
for library in "${libraries[@]}"; do
  if [[ "$mode" == bridge ]]; then
    verify_binary "$work/native/$target/sqlite/lib$library.dylib"
  else
    engine=sqlite
    if [[ "$library" == omnix_vector_c ]]; then engine=qdrant; fi
    verify_binary "$work/assets/$target-$engine-c-lib$library.dylib"
  fi
done

flutter create --no-pub --platforms="$host" "$work/storage_probe"
tests="$work/storage_probe/integration_test"
mkdir -p "$tests"
cp tool/sdk/apple/sqlite_test.dart "$tests/"
if [[ "$mode" == bridge ]]; then
  cp tool/sdk/apple/probe.yaml "$work/storage_probe/pubspec.yaml"
else
  cp tool/sdk/apple/adapters_test.dart "$tests/"
  engines=sqlite
  if [[ "$mode" == both ]]; then
    engines="sqlite, qdrant"
    cp tool/sdk/dart/vector_consumer.dart "$tests/"
    cp tool/sdk/apple/combined_test.dart "$tests/"
  fi
  sed -e '/bridge: prebuilt/d' -e "s/engines: .*/engines: [$engines]/" \
      -e 's/omnix_storage-assets/assets/' tool/sdk/apple/probe.yaml > "$work/storage_probe/pubspec.yaml"
fi
entry=integration_test/sqlite_test.dart
if [[ "$mode" == sqlite ]]; then entry=integration_test/adapters_test.dart; fi
if [[ "$mode" == both ]]; then entry=integration_test/combined_test.dart; fi
# The device job builds the same test code in AOT mode without launching it.
cd "$work/storage_probe"
flutter pub get
case "$target" in
  macos-arm64)
    flutter test "$entry" -d macos -r expanded
    ;;
  ios-sim-arm64)
    simulator=$(xcrun simctl list devices available -j | python3 -c '
import json, sys
devices = json.load(sys.stdin)["devices"]
print(next(d["udid"] for runtime in reversed(list(devices)) if ".iOS-" in runtime
           for d in devices[runtime] if d["name"].startswith("iPhone")))')
    xcrun simctl bootstatus "$simulator" -b
    flutter test "$entry" -d "$simulator" -r expanded
    ;;
  ios-arm64)
    flutter build ios --release --no-codesign --target "$entry"
    for library in "${libraries[@]}"; do
      verify_binary "build/ios/iphoneos/Runner.app/Frameworks/$library.framework/$library"
    done
    ;;
esac
