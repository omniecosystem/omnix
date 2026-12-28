// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

/// The bridge to a Rust-owned relational SQLite connection registry.
abstract interface class OmnixSqliteTransport {
  /// Opens an unencrypted database at an absolute file path.
  Future<BigInt> open(String path);

  /// Executes a serialized relational query or atomic batch.
  Future<String> request(BigInt id, String operation, String payload);

  /// Releases the connection after accepted work has completed.
  Future<void> close(BigInt id);
}
