// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:ffi';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;
// FRB 2.13 lifetime workaround using its existing generated ABI.
// ignore: implementation_imports
import 'package:flutter_rust_bridge/src/ffigen_generated/multi_package.dart'
    show MultiPackageCBinding;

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
