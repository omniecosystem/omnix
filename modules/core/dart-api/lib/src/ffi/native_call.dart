// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:ffi';

import 'package:ffi/ffi.dart';

import 'core.g.dart';

String takeString(Pointer<Char> value) {
  if (value == nullptr) throw StateError('Missing native result.');
  try {
    return value.cast<Utf8>().toDartString();
  } finally {
    omnix_string_free(value);
  }
}

void checkError(Pointer<Pointer<Char>> error) {
  final value = error.value;
  if (value == nullptr) return;
  final code = omnix_error_code(value);
  final message = takeString(value);
  error.value = nullptr;
  if (code == 1 || code == 2) throw ArgumentError(message);
  throw StateError('Core error $code: $message');
}
