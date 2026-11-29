// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary, loadExternalLibrary;

import '../../rust/frb_generated.dart' show RustLib;
import 'rust_library_lifetime_stub.dart'
    if (dart.library.ffi) 'rust_library_lifetime_io.dart';

Future<void>? _initialization;

/// Shares native bridge initialization across module adapters in this isolate.
Future<void> ensureRustInitialized() {
  final pending = _initialization;
  if (pending != null) return pending;
  if (RustLib.instance.initialized) return Future<void>.value();
  return _initialization ??= _initialize();
}

Future<void> _initialize() async {
  final library = await loadExternalLibrary(
    RustLib.kDefaultExternalLibraryLoaderConfig,
  );
  await initializeRustLibrary(library);
}

/// Retains the module registration for explicit trusted-library initialization.
Future<void> initializeRustLibrary(ExternalLibrary library) {
  retainRustLibrary(library);
  return RustLib.init(externalLibrary: library);
}
