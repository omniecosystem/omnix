// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'native_connection.dart';
import 'storage.g.dart';

final class SqliteFailure implements Exception {
  const SqliteFailure(this.code, this.message);
  final int code;
  final String message;

  @override
  String toString() => 'Omnix SQLite ($code): $message';
}

final class SqliteConnection extends NativeConnection<OmnixSqlite> {
  SqliteConnection(StorageApi api, String path, bool readOnly)
    : super(
        open: (arena, out, error) => api.omnix_sqlite_open(
          NativeConnection.input(path, arena),
          readOnly ? 1 : 0,
          out,
          error,
        ),
        request: api.omnix_sqlite_request,
        close: api.omnix_sqlite_close,
        free: api.omnix_sqlite_free,
        failure: SqliteFailure.new,
      );
}
