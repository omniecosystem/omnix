// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:ffi';
import 'dart:typed_data';

import 'package:core_abi_probe/src/core.g.dart';
import 'package:ffi/ffi.dart';

void main(List<String> args) => using((arena) {
  if (args.length != 2)
    throw ArgumentError('Expected library and text embedding model');
  final core = Core(DynamicLibrary.open(args.first));
  final error = arena<Pointer<Char>>();
  Pointer<Char> text(String s) => s.toNativeUtf8(allocator: arena).cast();
  String take(Pointer<Char> value) {
    try {
      return value.cast<Utf8>().toDartString();
    } finally {
      core.omnix_string_free(value);
    }
  }

  void check() {
    if (error.value != nullptr) throw StateError(take(error.value));
  }

  final encoder = core.omnix_encoder_open(text(args[1]), false, error);
  check();
  try {
    final dimension = arena<Size>();
    final profile = core.omnix_encoder_profile(encoder, dimension, error);
    check();
    final n = dimension.value;
    if (take(profile).isEmpty || n != 768)
      throw StateError('Unexpected profile');
    final out = arena<Float>(n);
    final part = arena<OmnixPart>();
    Float32List embed(String input, int task) {
      part.ref
        ..kind = 0
        ..data = text(input).cast()
        ..size = utf8.encode(input).length;
      final status = core.omnix_encoder_embed(
        encoder,
        task,
        part,
        1,
        out,
        n,
        error,
      );
      check();
      if (status != 0) throw StateError('Missing vector');
      return Float32List.fromList(out.asTypedList(n));
    }

    double dot(Float32List a, Float32List b) {
      double sum = 0;
      for (var i = 0; i < n; i++) {
        sum += a[i] * b[i];
      }
      return sum;
    }

    final q = embed('What is the capital of France?', 0);
    final a = embed('Paris is the capital city of France.', 1);
    final b = embed('Carrots grow underground.', 1);
    for (final v in [q, a, b]) {
      if (!v.every((x) => x.isFinite) || (dot(v, v) - 1).abs() > 0.01)
        throw StateError('Invalid vector');
    }
    if (dot(q, a) <= dot(q, b)) throw StateError('Incorrect retrieval ranking');
    out.value = 42;
    if (core.omnix_encoder_embed(encoder, 0, part, 1, out, n - 1, error) !=
            -1 ||
        out.value != 42 ||
        core.omnix_error_code(error.value) != 1 ||
        error.value == nullptr)
      throw StateError('Invalid buffer accepted');
    take(error.value);
    print(
      '$n dimensions. Paris ${dot(q, a)}, carrots ${dot(q, b)}. Short buffer rejected.',
    );
  } finally {
    core.omnix_encoder_close(encoder);
  }
});
