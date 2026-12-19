import 'dart:convert';

import 'sqlite_statement.dart';
import 'sqlite_transport.dart';
import 'sqlite_codec.dart';

part 'graph.dart';
part 'graph_index.dart';

/// A serialized, Rust-owned connection to a host-defined relational database.
///
/// Opening an existing SQLite file preserves its tables and schema version.
/// Hosts own schemas and migrations. Encryption and browser targets are not
/// supported. Select the `sqlite` native build component explicitly.
final class OmnixSqliteDatabase {
  /// Creates a lazy connection, optionally using a supplied test transport.
  OmnixSqliteDatabase({required String path, OmnixSqliteTransport? transport})
    : _path = path,
      _transport = transport ?? NativeOmnixSqliteTransport() {
    if (path.trim().isEmpty) throw ArgumentError.value(path, 'path');
  }

  final String _path;
  final OmnixSqliteTransport _transport;
  BigInt? _id;
  Future<void> _tail = Future.value();
  Future<void>? _closing;

  Future<T> _enqueue<T>(Future<T> Function() action) {
    if (_closing != null) {
      return Future.error(StateError('SQLite store is closed.'));
    }
    final result = _tail.then((_) => action());
    _tail = result.then<void>((_) {}, onError: (Object _, StackTrace _) {});
    return result;
  }

  Future<void> _open() async {
    _id ??= await _transport.open(_path);
  }

  /// Opens the connection without creating or migrating tables.
  Future<void> initialize() => _enqueue(_open);

  /// Creates a consistent SQLite backup, including committed WAL contents.
  ///
  /// The absolute destination must not exist. A failed backup prevents callers
  /// from safely proceeding with a migration; it must not be treated as success.
  Future<void> backup(String destination) => _enqueue(() async {
    await _open();
    await _transport.request(_id!, 'backup', jsonEncode(destination));
  });

  /// Executes a read-only query with an explicit row limit.
  ///
  /// Exceeding the limit reports an error; results are never silently truncated.
  Future<OmnixSqliteResult> query(
    String sql, {
    List<Object?> parameters = const [],
    int rowLimit = 10000,
  }) {
    final commands = snapshotSqliteCommands([
      OmnixSqliteStatement(
        sql,
        parameters: parameters,
        query: true,
        rowLimit: rowLimit,
      ),
    ]);
    return _enqueue(() async {
      final payload = await encodeSqliteCommands(commands, batch: false);
      await _open();
      return decodeSqliteQuery(
        await _transport.request(_id!, 'query', payload),
      );
    });
  }

  /// Runs all statements in one native transaction, rolling back on any failure.
  ///
  /// Statements may modify schemas and `user_version`, but may not issue their
  /// own transaction controls, attach databases or change connection pragmas.
  /// Queries inside the batch can observe preceding writes atomically.
  Future<List<OmnixSqliteResult>> batch(List<OmnixSqliteStatement> statements) {
    // Snapshot mutable arguments before this operation enters the queue.
    final commands = snapshotSqliteCommands(statements);
    return _enqueue(() async {
      final payload = await encodeSqliteCommands(commands, batch: true);
      await _open();
      return decodeSqliteBatch(
        await _transport.request(_id!, 'batch', payload),
      );
    });
  }

  /// Drains accepted work and releases the native connection exactly once.
  Future<void> close() => _closing ??= _tail.then((_) async {
    final id = _id;
    if (id != null) await _transport.close(id);
  });
}
