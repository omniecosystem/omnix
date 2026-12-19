import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;
import 'package:omnix_storage/src/rust/frb_generated.dart';
import 'package:path/path.dart' as p;

/// The Dart test runner stages the native asset outside the executable folder.
Future<void> loadTestBridge() async {
  if (RustLib.instance.initialized) return;
  final name = switch (Platform.operatingSystem) {
    'windows' => 'omnix_storage_bridge.dll',
    'linux' => 'libomnix_storage_bridge.so',
    'macos' => 'libomnix_storage_bridge.dylib',
    _ => throw UnsupportedError('Desktop integration test only'),
  };
  final path = p.absolute('.dart_tool', 'lib', name);
  if (!File(path).existsSync()) {
    throw StateError('Run dart test from the package root. Missing $path');
  }
  await RustLib.init(externalLibrary: ExternalLibrary.open(path));
}
