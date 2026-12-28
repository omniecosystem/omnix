// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'native_connection.dart';
import 'vector.g.dart';

final class VectorFailure implements Exception {
  const VectorFailure(this.code, this.message);
  final int code;
  final String message;

  @override
  String toString() => 'Omnix vector ($code): $message';
}

final class VectorConnection extends NativeConnection<OmnixVector> {
  VectorConnection(String path, String profile)
    : super(
        open: (arena, out, error) => omnix_vector_open(
          NativeConnection.input(path, arena),
          NativeConnection.input(profile, arena),
          out,
          error,
        ),
        request: omnix_vector_request,
        close: omnix_vector_close,
        free: omnix_vector_free,
        failure: VectorFailure.new,
      );
}
