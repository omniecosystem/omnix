// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'rust/api/relational.dart' as native;
import 'rust_initialization.dart';
import 'sqlite_contract.dart';

export 'sqlite_contract.dart';

/// The native SQLite transport, independent of inference initialization.
final class NativeOmnixSqliteTransport implements OmnixSqliteTransport {
  @override
  Future<BigInt> open(String path) async {
    await ensureRustInitialized();
    return native.sqliteOpen(path: path);
  }

  @override
  Future<String> request(BigInt id, String operation, String payload) =>
      native.sqliteRequest(id: id, operation: operation, payload: payload);

  @override
  Future<void> close(BigInt id) => native.sqliteClose(id: id);
}
