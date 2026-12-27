import 'dart:convert';
import 'dart:ffi';

import 'package:ffi/ffi.dart';

import 'src/storage.g.dart';

/// Native snapshot diagnostics, distinct from worker lifecycle failures.
final class SnapshotFailure extends StateError {
  SnapshotFailure(super.message);
}

/// Synchronous C callbacks. Use a worker isolate in a UI application.
final class SnapshotStore {
  SnapshotStore._(this._api, this._handle);

  final StorageApi _api;
  Pointer<OmnixStorage> _handle;

  static SnapshotStore open(DynamicLibrary library, String path) {
    return fromApi(StorageApi(library), path);
  }

  static SnapshotStore fromApi(StorageApi api, String path) {
    return using((arena) {
      final error = arena<Pointer<Char>>();
      final handle = api.omnix_storage_open(_input(path, arena), error);
      if (handle == nullptr) _fail(api, error.value);
      return SnapshotStore._(api, handle);
    });
  }

  static Pointer<Char> _input(String value, Arena arena) {
    if (value.contains('\u0000')) throw ArgumentError('Embedded NUL');
    return value.toNativeUtf8(allocator: arena).cast();
  }

  static Never _fail(StorageApi api, Pointer<Char> message) {
    if (message == nullptr) throw StateError('Missing Storage error');
    try {
      throw SnapshotFailure(message.cast<Utf8>().toDartString());
    } finally {
      api.omnix_storage_error_free(message);
    }
  }

  int _call(int Function(Arena, Pointer<Pointer<Char>>) operation) {
    if (_handle == nullptr) throw StateError('Store closed');
    return using((arena) {
      final error = arena<Pointer<Char>>();
      final status = operation(arena, error);
      if (status != 0 && status != 1) _fail(_api, error.value);
      return status;
    });
  }

  void write(String snapshot) {
    _call(
      (arena, error) =>
          _api.omnix_storage_write(_handle, _input(snapshot, arena), error),
    );
  }

  void delete(String id) {
    _call(
      (arena, error) =>
          _api.omnix_storage_delete(_handle, _input(id, arena), error),
    );
  }

  String? read(String id) => _visit(id)?.single;
  List<String> records() => _visit(null)!;

  List<String>? _visit(String? id) {
    final rows = <List<int>>[];
    // Visits run on this isolate's thread. Native memory expires on return.
    final visit =
        NativeCallable<
          Void Function(Pointer<Void>, Pointer<Uint8>, Size)
        >.isolateLocal((Pointer<Void> _, Pointer<Uint8> bytes, int length) {
          rows.add(bytes.asTypedList(length).toList(growable: false));
        });
    try {
      final status = _call(
        (arena, error) => id == null
            ? _api.omnix_storage_records(
                _handle,
                visit.nativeFunction,
                nullptr,
                error,
              )
            : _api.omnix_storage_read(
                _handle,
                _input(id, arena),
                visit.nativeFunction,
                nullptr,
                error,
              ),
      );
      return status == 1 ? null : rows.map(utf8.decode).toList();
    } finally {
      visit.close();
    }
  }

  void close() {
    if (_handle == nullptr) return;
    _call((_, error) {
      final handle = _handle;
      _handle = nullptr; // Close consumes the handle even on failure.
      return _api.omnix_storage_close(handle, error);
    });
  }
}
