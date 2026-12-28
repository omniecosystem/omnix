// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'package:code_assets/code_assets.dart';
import 'package:test/test.dart';

import '../tool/src/bridge_target.dart';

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
    expect(bridgeTarget(OS.windows, Architecture.x64), 'windows-x64');
    expect(bridgeTarget(OS.android, cpu), 'android-arm64');
  });
}
