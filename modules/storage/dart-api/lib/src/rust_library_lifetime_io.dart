// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:ffi';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;
// FRB 2.13 lifetime workaround using its existing generated ABI.
// ignore: implementation_imports
import 'package:flutter_rust_bridge/src/ffigen_generated/multi_package.dart'
    show MultiPackageCBinding;

// Resolve the registered code asset first. Dart stages it in its own lib
// directory, which is not on the Windows executable search path. The Windows
// loader can reopen the mapped module by name without searching the project.
@Native<Int32 Function()>(
  assetId: 'package:omnix_storage/src/rust/frb_generated.io.dart',
  symbol: 'frb_get_rust_content_hash',
)
external int _loadBridge();

ExternalLibrary? windowsBridge() {
  if (!Platform.isWindows) return null;
  _loadBridge();
  return ExternalLibrary.open('omnix_storage_bridge.dll');
}

// Each independently usable module retains its own native-library registration.
// FRB 2.13's Dart watcher is isolate-wide, while its Rust counter is per library.
_RustLibraryLifetime? _lifetime;

void retainRustLibrary(ExternalLibrary library) {
  _lifetime ??= _RustLibraryLifetime(library);
}

final class _RustLibraryLifetime implements Finalizable {
  _RustLibraryLifetime(this.library) {
    final binding = MultiPackageCBinding(library.ffiDynamicLibrary);
    _finalizer = NativeFinalizer(binding.frb_create_shutdown_callback());
    _finalizer.attach(this, Pointer<Void>.fromAddress(0));
  }

  // Keep both the library and registration alive until this isolate exits.
  final ExternalLibrary library;
  late final NativeFinalizer _finalizer;
}
