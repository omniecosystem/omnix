// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:ffi';

import 'src/sqlite_connection.dart';
import 'src/storage.g.dart';
import 'src/storage_worker.dart';

export 'src/sqlite_connection.dart' show SqliteFailure;
export 'src/storage_worker.dart' show StorageWorker;

abstract final class SqliteWorker {
  static Future<StorageWorker> open(
    String library,
    String path, {
    bool readOnly = false,
  }) => start(
    () => StorageApi(DynamicLibrary.open(library)),
    path,
    readOnly: readOnly,
  );

  /// Resolve the library on the worker, never send native handles across isolates.
  static Future<StorageWorker> start(
    StorageApi Function() load,
    String path, {
    bool readOnly = false,
  }) => StorageWorker.start(() => SqliteConnection(load(), path, readOnly));
}
