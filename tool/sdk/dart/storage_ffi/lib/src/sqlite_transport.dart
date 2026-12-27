// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import '../sqlite_worker.dart';
import 'sqlite_api.dart';
import 'sqlite_contract.dart';
import 'worker_registry.dart';

export 'sqlite_contract.dart';

final class NativeOmnixSqliteTransport
    with WorkerRegistry
    implements OmnixSqliteTransport {
  @override
  Future<BigInt> open(String path) async =>
      register(await SqliteWorker.start(loadSqliteApi, path));
}
