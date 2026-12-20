import 'rust/api/relational.dart' as native;
import 'rust_initialization.dart';

/// The bridge to a Rust-owned relational SQLite connection registry.
abstract interface class OmnixSqliteTransport {
  /// Opens an unencrypted database at an absolute file path.
  Future<BigInt> open(String path);

  /// Executes a serialized relational query or atomic batch.
  Future<String> request(BigInt id, String operation, String payload);

  /// Releases the connection after accepted work has completed.
  Future<void> close(BigInt id);
}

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
