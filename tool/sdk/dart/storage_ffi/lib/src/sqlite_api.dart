// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:ffi';
import 'bundled.g.dart' as bundled;
import 'storage.g.dart';

// Bind through Dart's asset resolver on the database worker. The same
// connection implementation also supports explicit DLLs in the ABI tests.
StorageApi loadSqliteApi() => StorageApi.fromLookup(<T extends NativeType>(
  String name,
) {
  final address = switch (name) {
    'omnix_sqlite_open' => bundled.addresses.omnix_sqlite_open,
    'omnix_sqlite_close' => bundled.addresses.omnix_sqlite_close,
    'omnix_sqlite_request' => bundled.addresses.omnix_sqlite_request,
    'omnix_sqlite_free' => bundled.addresses.omnix_sqlite_free,
    'omnix_storage_open' => bundled.addresses.omnix_storage_open,
    'omnix_storage_close' => bundled.addresses.omnix_storage_close,
    'omnix_storage_records' => bundled.addresses.omnix_storage_records,
    'omnix_storage_read' => bundled.addresses.omnix_storage_read,
    'omnix_storage_write' => bundled.addresses.omnix_storage_write,
    'omnix_storage_delete' => bundled.addresses.omnix_storage_delete,
    'omnix_storage_error_free' => bundled.addresses.omnix_storage_error_free,
    _ => throw UnsupportedError('Unknown SQLite export $name'),
  };
  return address.cast<T>();
});
