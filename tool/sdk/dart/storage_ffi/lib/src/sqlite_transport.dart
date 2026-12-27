// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:ffi';
import '../sqlite_worker.dart';
import 'bundled.g.dart' as bundled;
import 'sqlite_contract.dart';
import 'storage.g.dart';
import 'worker_registry.dart';

export 'sqlite_contract.dart';

// Bind through Dart's asset resolver on the database worker. The same
// connection implementation also supports explicit DLLs in the ABI tests.
StorageApi _load() =>
    StorageApi.fromLookup(<T extends NativeType>(String name) {
      final address = switch (name) {
        'omnix_sqlite_open' => bundled.addresses.omnix_sqlite_open,
        'omnix_sqlite_close' => bundled.addresses.omnix_sqlite_close,
        'omnix_sqlite_request' => bundled.addresses.omnix_sqlite_request,
        'omnix_sqlite_free' => bundled.addresses.omnix_sqlite_free,
        _ => throw UnsupportedError('Unknown SQLite export $name'),
      };
      return address.cast<T>();
    });

final class NativeOmnixSqliteTransport
    with WorkerRegistry
    implements OmnixSqliteTransport {
  @override
  Future<BigInt> open(String path) async =>
      register(await SqliteWorker.start(_load, path));
}
