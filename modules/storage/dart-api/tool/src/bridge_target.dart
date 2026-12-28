// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'package:code_assets/code_assets.dart';

// ARM64 devices and Apple Silicon simulators use different Mach-O platforms.
String bridgeTarget(OS os, Architecture architecture, {IOSSdk? sdk}) {
  if (os == OS.iOS) {
    if (sdk == IOSSdk.iPhoneSimulator) return 'ios-sim-${architecture.name}';
    if (sdk != IOSSdk.iPhoneOS) throw ArgumentError('Missing iOS SDK.');
    return 'ios-${architecture.name}';
  }
  return '${os.name}-${architecture.name}';
}
