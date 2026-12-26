// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'package:code_assets/code_assets.dart';
import 'package:test/test.dart';

import '../tool/src/prebuilt_bridge.dart';

void main() {
  test('Apple Silicon selects distinct device and simulator assets', () {
    const cpu = Architecture.arm64;
    expect(bridgeTarget(OS.macOS, cpu), 'macos-arm64');
    expect(bridgeTarget(OS.iOS, cpu, sdk: IOSSdk.iPhoneOS), 'ios-arm64');
    expect(
      bridgeTarget(OS.iOS, cpu, sdk: IOSSdk.iPhoneSimulator),
      'ios-sim-arm64',
    );
    expect(() => bridgeTarget(OS.iOS, cpu), throwsArgumentError);
    for (final target in ['macos-arm64', 'ios-arm64', 'ios-sim-arm64']) {
      expect(
        bridgeName(target, 'omnix_storage'),
        'libomnix_storage_bridge.dylib',
      );
    }
    expect(
      () => bridgeName('ios-x64', 'omnix_storage'),
      throwsUnsupportedError,
    );
    expect(bridgeTarget(OS.windows, Architecture.x64), 'windows-x64');
    expect(bridgeTarget(OS.android, cpu), 'android-arm64');
  });
}
