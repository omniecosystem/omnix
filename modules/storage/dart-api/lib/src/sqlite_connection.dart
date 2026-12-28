// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'native_connection.dart';
import 'sqlite.g.dart';

final class SqliteFailure implements Exception {
  const SqliteFailure(this.code, this.message);
  final int code;
  final String message;

  @override
  String toString() => 'Omnix SQLite ($code): $message';
}

final class SqliteConnection extends NativeConnection<OmnixSqlite> {
  SqliteConnection(String path, bool readOnly)
    : super(
        open: (arena, out, error) => omnix_sqlite_open(
          NativeConnection.input(path, arena),
          readOnly ? 1 : 0,
          out,
          error,
        ),
        request: omnix_sqlite_request,
        close: omnix_sqlite_close,
        free: omnix_sqlite_free,
        failure: SqliteFailure.new,
      );
}
