// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:ffi';
import 'package:ffi/ffi.dart';

import 'storage_worker.dart';

typedef _Slot = Pointer<Pointer<Char>>;

/// Shared ownership rules for the two generated APIs. Every pointer stays
/// on the worker and is freed by the library that allocated it.
abstract base class NativeConnection<H extends Opaque>
    implements StorageConnection {
  NativeConnection({
    required int Function(Arena, Pointer<Pointer<H>>, _Slot) open,
    required int Function(
      Pointer<H>,
      Pointer<Char>,
      Pointer<Char>,
      _Slot,
      _Slot,
    )
    request,
    required int Function(Pointer<H>, _Slot) close,
    required void Function(Pointer<Char>) free,
    required Exception Function(int, String) failure,
  }) : _request = request,
       _close = close,
       _free = free,
       _failure = failure {
    _handle = _call((arena, error) {
      final out = arena<Pointer<Void>>().cast<Pointer<H>>();
      _check(open(arena, out, error), error);
      return out.value;
    });
  }

  late Pointer<H> _handle;
  final int Function(Pointer<H>, Pointer<Char>, Pointer<Char>, _Slot, _Slot)
  _request;
  final int Function(Pointer<H>, _Slot) _close;
  final void Function(Pointer<Char>) _free;
  final Exception Function(int, String) _failure;

  static Pointer<Char> input(String value, Arena arena) {
    if (value.contains('\u0000')) throw ArgumentError('Embedded NUL');
    return value.toNativeUtf8(allocator: arena).cast();
  }

  T _call<T>(T Function(Arena, _Slot) work) => using((arena) {
    final error = arena<Pointer<Char>>();
    try {
      return work(arena, error);
    } finally {
      _free(error.value);
    }
  });

  void _check(int status, _Slot error) {
    if (status == 0) return;
    throw _failure(
      status,
      error.value == nullptr
          ? 'Native request failed'
          : error.value.cast<Utf8>().toDartString(),
    );
  }

  @override
  String request(String operation, String payload) => _call((arena, error) {
    if (_handle == nullptr) throw StateError('Storage connection closed');
    final out = arena<Pointer<Char>>();
    try {
      _check(
        _request(
          _handle,
          input(operation, arena),
          input(payload, arena),
          out,
          error,
        ),
        error,
      );
      return out.value.cast<Utf8>().toDartString();
    } finally {
      _free(out.value);
    }
  });

  @override
  void close() {
    if (_handle == nullptr) return;
    _call((arena, error) {
      final handle = _handle;
      _handle = nullptr;
      _check(_close(handle, error), error);
    });
  }
}
