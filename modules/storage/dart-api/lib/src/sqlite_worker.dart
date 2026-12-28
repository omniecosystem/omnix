// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'sqlite_connection.dart';
import 'storage_worker.dart';

export 'sqlite_connection.dart' show SqliteFailure;
export 'storage_worker.dart' show StorageWorker;

abstract final class SqliteWorker {
  static Future<StorageWorker> open(String path, {bool readOnly = false}) =>
      StorageWorker.start(() => SqliteConnection(path, readOnly));
}
