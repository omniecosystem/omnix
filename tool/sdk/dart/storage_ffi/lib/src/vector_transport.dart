// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'storage_worker.dart';
import 'vector_contract.dart';
import 'vector_connection.dart';
import 'worker_registry.dart';

final class NativeOmnixVectorTransport
    with WorkerRegistry
    implements OmnixVectorTransport {
  @override
  Future<BigInt> open(String path, String profile) async => register(
    await StorageWorker.start(() => VectorConnection(path, profile)),
  );
}
