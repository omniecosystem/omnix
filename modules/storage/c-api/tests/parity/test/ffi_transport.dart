import 'package:omnix_storage/omnix_storage.dart';
import 'package:storage_c_bindings/sqlite_worker.dart';

/// Test adapter for the existing Dart SDK. IDs never contain pointer addresses.
final class FfiTransport implements OmnixSqliteTransport {
  FfiTransport(this.library);
  final String library;
  final _workers = <BigInt, StorageWorker>{};
  BigInt _next = BigInt.zero;

  @override
  Future<BigInt> open(String path) async {
    final worker = await SqliteWorker.open(library, path);
    _next += BigInt.one;
    final id = _next;
    _workers[id] = worker;
    return id;
  }

  @override
  Future<String> request(BigInt id, String operation, String payload) async {
    final worker = _workers[id];
    if (worker == null) throw StateError('Unknown SQLite handle');
    return worker.request(operation, payload);
  }

  @override
  Future<void> close(BigInt id) async {
    await _workers.remove(id)?.close();
  }
}
