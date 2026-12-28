// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:ffi';
import 'dart:io';

import 'package:ffi/ffi.dart';

import 'core.g.dart';

CoreBindings loadCore(String library) {
  if (!File(library).isAbsolute || library.contains('\x00')) {
    throw ArgumentError('Expected an absolute library path.');
  }
  return CoreBindings(DynamicLibrary.open(library));
}

String takeString(CoreBindings api, Pointer<Char> value) {
  if (value == nullptr) throw StateError('Missing native result.');
  try {
    return value.cast<Utf8>().toDartString();
  } finally {
    api.omnix_string_free(value);
  }
}

void checkError(CoreBindings api, Pointer<Pointer<Char>> error) {
  final value = error.value;
  if (value == nullptr) return;
  final code = api.omnix_error_code(value);
  final message = takeString(api, value);
  error.value = nullptr;
  if (code == 1 || code == 2) throw ArgumentError(message);
  throw StateError('Core error $code: $message');
}
