import 'rust/api/storage.dart' as native;
import 'rust_initialization.dart';
import 'storage_contract.dart';

export 'storage_contract.dart';

/// The native transport used by standalone and coordinated Storage consumers.
final class NativeOmnixStorageTransport implements OmnixStorageTransport {
  @override
  Future<BigInt> open(String path) async {
    await ensureRustInitialized();
    return native.storageOpen(path: path);
  }

  @override
  Future<String> request(BigInt id, String operation, String payload) =>
      native.storageRequest(id: id, operation: operation, payload: payload);

  @override
  Future<void> close(BigInt id) => native.storageClose(id: id);
}
