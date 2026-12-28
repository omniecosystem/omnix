// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

part of 'installer.dart';

typedef _Request = ({
  String library,
  String root,
  OmnixModelSpec spec,
  String source,
  bool network,
  String? token,
});

/// Keep a single snapshot even when a listener is paused or never attaches.
/// The owning isolate frees the cancellation handle after the worker exits.
final class _Transfer implements InstallationJob {
  _Transfer(this._api, _Request request)
    : _handle = _api.omnix_cancellation_new(),
      _latest = OmnixInstallationProgress(
        phase: 'starting',
        received: 0,
        total: request.spec.bytes,
      ) {
    _active++;
    // Let the caller attach a listener or cancel before the worker starts.
    _done = Future<void>(() => _start(request));
  }
  // Bound concurrent workers across all stores in this host isolate.
  static int _active = 0;
  static const maxActive = 32;

  final CoreBindings _api;
  final Pointer<OmnixCancellation> _handle;
  late final Future<void> _done;
  OmnixInstallationProgress _latest;
  bool _cancelled = false;

  Future<void> _start(_Request request) async {
    final port = ReceivePort();
    port.listen((update) {
      if (!_latest.terminal) _latest = update as OmnixInstallationProgress;
    });
    final size = request.spec.bytes;
    try {
      final path = await _runTransfer(request, _handle.address, port.sendPort);
      _latest = OmnixInstallationProgress(
        phase: 'installed',
        received: size,
        total: size,
        path: path,
      );
    } catch (e) {
      _latest = OmnixInstallationProgress(
        phase: _cancelled ? 'cancelled' : 'failed',
        received: _latest.received,
        total: size,
        error: e.toString(),
      );
    } finally {
      _active--;
      port.close();
      _api.omnix_cancellation_free(_handle);
    }
  }

  @override
  Future<OmnixInstallationProgress> status() async => _latest;
  @override
  Future<void> cancel() async {
    if (_latest.terminal || _cancelled) return;
    _cancelled = true;
    _api.omnix_cancel(_handle);
  }

  @override
  Future<void> release() => _done;
}

// Restrict captures to sendable values. Only the cancellation flag is shared.
Future<String> _runTransfer(_Request request, int address, SendPort progress) =>
    Isolate.run(
      () => _install(request, address, progress),
      debugName: 'Omnix model transfer',
    );

String _install(_Request request, int address, SendPort progress) =>
    using((arena) {
      final c = _Call(loadCore(request.library), arena, request.root);
      final clock = Stopwatch()..start();
      int? previous;
      final callback =
          NativeCallable<
            Void Function(Pointer<Void>, Uint32, Uint64, Uint64)
          >.isolateLocal((Pointer<Void> _, int phase, int received, int total) {
            if (previous == phase && clock.elapsedMilliseconds < 150) return;
            previous = phase;
            clock.reset();
            progress.send(
              OmnixInstallationProgress(
                phase: phase == 0 ? 'transferring' : 'verifying',
                received: received,
                total: total,
              ),
            );
          });
      try {
        return c.read(
          c.api.omnix_install_model(
            c.root,
            c.spec(request.spec),
            c.text(request.source),
            request.network,
            request.token == null ? nullptr : c.text(request.token!),
            Pointer<OmnixCancellation>.fromAddress(address),
            callback.nativeFunction,
            nullptr,
            c.error,
          ),
        );
      } finally {
        callback.close();
      }
    });
