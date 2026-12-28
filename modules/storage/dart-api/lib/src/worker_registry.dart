// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'storage_worker.dart';

/// Keep opaque native addresses inside the worker that owns them.
mixin WorkerRegistry {
  final _workers = <BigInt, StorageWorker>{};
  BigInt _next = BigInt.zero;

  BigInt register(StorageWorker worker) {
    _next += BigInt.one;
    final id = _next;
    _workers[id] = worker;
    return id;
  }

  Future<String> request(BigInt id, String operation, String payload) async {
    final worker = _workers[id];
    if (worker == null) throw StateError('Unknown storage handle');
    return worker.request(operation, payload);
  }

  Future<void> close(BigInt id) async {
    await _workers.remove(id)?.close();
  }
}
