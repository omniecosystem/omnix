// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

/// Local SQLite and vector storage through the Omnix C ABI.
library;

export 'src/sqlite_database.dart' show OmnixSqliteDatabase;
export 'src/sqlite_statement.dart';
export 'src/sqlite_contract.dart';
export 'src/sqlite_connection.dart' show SqliteFailure;
export 'src/vector_store.dart';
export 'src/vector_connection.dart' show VectorFailure;
