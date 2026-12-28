// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:ffi';
import 'dart:isolate';

import 'package:ffi/ffi.dart';

import '../../model_installation_types.dart';
import '../installation_job.dart';
import 'core.g.dart';
import 'installer_stub.dart' as contract;
import 'native_call.dart';

part 'installation_worker.dart';

/// Only send paths and metadata to workers. Each worker opens its own bindings.
final class FfiInstaller implements contract.FfiInstaller {
  FfiInstaller(this.library, this.root);
  final String library;
  final String root;

  Future<T> _run<T>(T Function(_Call) action) => Isolate.run(
    () => using((arena) => action(_Call(loadCore(library), arena, root))),
    debugName: 'Omnix model store',
  );

  @override
  Future<List<OmnixInstalledModel>> installed() => _run((c) {
    final list =
        jsonDecode(c.read(c.api.omnix_list_models(c.root, c.error))) as List;
    return [for (final record in list) OmnixInstalledModel.fromJson(record)];
  });

  @override
  Future<String?> remove(OmnixModelSpec spec) => _run(
    (c) =>
        jsonDecode(
              c.read(c.api.omnix_remove_model(c.root, c.spec(spec), c.error)),
            )
            as String?,
  );

  @override
  Future<OmnixInstalledModel> adoptFile(OmnixModelSpec spec, String path) =>
      _run((c) {
        final adopted = c.read(
          c.api.omnix_adopt_model(
            c.root,
            c.spec(spec),
            c.text(path),
            c.cancellation(),
            c.error,
          ),
        );
        return OmnixInstalledModel(spec: spec, path: adopted);
      });

  @override
  Future<OmnixTransferReservation> reserveTransfer(OmnixModelSpec spec) =>
      _run((c) {
        final value = c.read(
          c.api.omnix_reserve_transfer(c.root, c.spec(spec), nullptr, c.error),
        );
        return OmnixTransferReservation.fromJson(jsonDecode(value));
      });

  @override
  Future<List<OmnixTransferReservation>> pendingTransfers() => _run((c) {
    final value = c.read(
      c.api.omnix_pending_transfers(c.root, nullptr, c.error),
    );
    return [
      for (final record in jsonDecode(value) as List)
        OmnixTransferReservation.fromJson(record),
    ];
  });

  @override
  Future<OmnixInstalledModel> completeTransfer(String id) => _run((c) {
    final value = c.read(
      c.api.omnix_complete_transfer_record(
        c.root,
        c.text(id),
        c.cancellation(),
        c.error,
      ),
    );
    return OmnixInstalledModel.fromJson(jsonDecode(value));
  });

  @override
  InstallationJob install(
    OmnixModelSpec spec,
    String source,
    bool network,
    String? token,
  ) {
    final api = loadCore(library);
    using((arena) {
      final c = _Call(api, arena, root);
      final status = api.omnix_validate_installation(
        c.root,
        c.spec(spec),
        c.error,
      );
      checkError(api, c.error);
      if (status != 0) throw ArgumentError('Invalid model installation.');
    });
    if (_Transfer._active >= _Transfer.maxActive) {
      throw StateError('Too many concurrent model installations.');
    }
    return _Transfer(api, (
      library: library,
      root: root,
      spec: spec,
      source: source,
      network: network,
      token: token,
    ));
  }
}

/// Borrows input strings for one synchronous C operation.
final class _Call {
  _Call(this.api, this.arena, String path) {
    root = text(path);
  }
  final CoreBindings api;
  final Arena arena;
  late final Pointer<Char> root;
  late final error = arena<Pointer<Char>>();

  Pointer<Char> text(String s) {
    if (s.contains('\x00')) {
      throw ArgumentError('Embedded null byte in installation input.');
    }
    return s.toNativeUtf8(allocator: arena).cast();
  }

  Pointer<Char> spec(OmnixModelSpec spec) => text(jsonEncode(spec.toJson()));

  Pointer<OmnixCancellation> cancellation() {
    final handle = api.omnix_cancellation_new();
    arena.onReleaseAll(() => api.omnix_cancellation_free(handle));
    return handle;
  }

  String read(Pointer<Char> result) {
    checkError(api, error);
    return takeString(api, result);
  }
}
