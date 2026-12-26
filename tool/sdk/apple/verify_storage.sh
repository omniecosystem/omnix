#!/usr/bin/env bash
# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail

target=$1
work=$2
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

verify_binary "$work/native/$target/sqlite/libomnix_storage_bridge.dylib"
flutter create --no-pub --platforms="$host" "$work/storage_probe"
mkdir -p "$work/storage_probe/integration_test"
cp tool/sdk/apple/sqlite_test.dart "$work/storage_probe/integration_test/"
cp tool/sdk/apple/probe.yaml "$work/storage_probe/pubspec.yaml"
# The device job builds the same test code in AOT mode without launching it.
cd "$work/storage_probe"
flutter pub get
case "$target" in
  macos-arm64)
    flutter test integration_test/sqlite_test.dart -d macos -r expanded
    ;;
  ios-sim-arm64)
    simulator=$(xcrun simctl list devices available -j | python3 -c '
import json, sys
devices = json.load(sys.stdin)["devices"]
print(next(d["udid"] for runtime in reversed(list(devices)) if ".iOS-" in runtime
           for d in devices[runtime] if d["name"].startswith("iPhone")))')
    xcrun simctl bootstatus "$simulator" -b
    flutter test integration_test/sqlite_test.dart -d "$simulator" -r expanded
    ;;
  ios-arm64)
    flutter build ios --release --no-codesign --target integration_test/sqlite_test.dart
    verify_binary build/ios/iphoneos/Runner.app/Frameworks/omnix_storage_bridge.framework/omnix_storage_bridge
    ;;
esac
