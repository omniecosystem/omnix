// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import '../snapshot_store.dart';
import 'sqlite_api.dart';
import 'storage_contract.dart';
import 'storage_worker.dart';
import 'worker_registry.dart';

export 'storage_contract.dart';

final class NativeOmnixStorageTransport
    with WorkerRegistry
    implements OmnixStorageTransport {
  // Preserve the existing string diagnostics for snapshot callers only.
  Future<T> _compat<T>(Future<T> result) async {
    try {
      return await result;
    } on SnapshotFailure catch (error, stack) {
      Error.throwWithStackTrace(error.message, stack);
    }
  }

  @override
  Future<BigInt> open(String path) async =>
      register(await _compat(StorageWorker.start(() => _Snapshots(path))));

  @override
  Future<String> request(BigInt id, String operation, String payload) =>
      _compat(super.request(id, operation, payload));

  @override
  Future<void> close(BigInt id) => _compat(super.close(id));
}

final class _Snapshots implements StorageConnection {
  _Snapshots(String path)
    : _store = SnapshotStore.fromApi(loadSqliteApi(), path);

  final SnapshotStore _store;

  @override
  String request(String operation, String payload) {
    switch (operation) {
      case 'records':
        return '[${_store.records().join(',')}]';
      case 'read':
        return _store.read(payload) ?? 'null';
      case 'write':
        _store.write(payload);
        return 'null';
      case 'delete':
        _store.delete(payload);
        return 'null';
      default:
        throw ArgumentError.value(operation, 'operation');
    }
  }

  @override
  void close() => _store.close();
}
