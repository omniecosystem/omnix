// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
import 'dart:async';
import 'rust/api/matter_host.dart' as native;
import 'rust_initialization.dart';

/// A typed bridge transport for a retained Matter host session.
///
/// Implementations must preserve Rust validation, deadlines and host ownership.
/// This interface contains no commissioning or platform-service implementation.
abstract interface class OmnixMatterHostTransport {
  /// Sends an On/Off command without claiming attribute readback.
  Future<void> setOnOff(bool on);

  /// Reads the device's current On/Off attribute.
  Future<bool> readOnOff();

  /// Detaches the frontend and reports host shutdown failures.
  Future<void> close();
}

/// A Dart frontend for platform-owned Matter host commands.
///
/// Windows reconnect and disposable-fixture factories are separate. Android
/// requires explicit registration of its retained JNI owner.
/// Platform services remain host-owned; this class implements no
/// Matter protocol. Concurrent calls are rejected instead of queued unboundedly.
final class OmnixMatterHost {
  static final _maximumNodeId = BigInt.parse('18446744004990074879');

  static void _validateNodeId(BigInt nodeId) {
    if (nodeId <= BigInt.zero || nodeId > _maximumNodeId) {
      throw ArgumentError('Invalid operational Matter node ID.');
    }
  }

  static void _validateTarget(BigInt nodeId, int endpoint) {
    _validateNodeId(nodeId);
    if (endpoint < 1 || endpoint > 65535) {
      throw ArgumentError('Invalid non-root Matter endpoint.');
    }
  }

  /// Lists saved paired Windows node IDs without contacting devices.
  ///
  /// Requires the same verified [bundle] and private [storage] as [openWindows].
  /// The inventory lease is exclusive: close an active controller first.
  /// Results do not establish reachability, supported endpoints or user consent
  /// to execute actions. Unsupported builds fail rather than returning an
  /// apparently empty inventory.
  /// Native inventory failures are reported as [StateError].
  static Future<List<BigInt>> listWindowsPairedNodes({
    required String bundle,
    required String storage,
  }) async {
    await ensureRustInitialized();
    try {
      final nodes = await native.matterHostListWindowsNodes(
        bundle: bundle,
        storage: storage,
      );
      return List<BigInt>.unmodifiable(nodes.map((node) => node.nodeId));
    } catch (error, stack) {
      Error.throwWithStackTrace(
        StateError('Could not read Matter paired inventory: $error'),
        stack,
      );
    }
  }

  /// Lists the Android host's fabric-scoped catalogue of verified pairings.
  ///
  /// Requires `matter_backend: android_host` and a registered SDK owner exposing
  /// the inventory methods. Close any active frontend first. The host supplies
  /// its persisted catalogue; this call neither commissions nor persists nodes.
  /// Missing catalogue support fails rather than appearing empty.
  static Future<List<BigInt>> listAndroidPairedNodes() async {
    await ensureRustInitialized();
    try {
      final nodes = await native.matterHostListAndroidNodes();
      return List<BigInt>.unmodifiable(nodes.map((node) => node.nodeId));
    } catch (error, stack) {
      Error.throwWithStackTrace(
        StateError('Could not read Android Matter inventory: $error'),
        stack,
      );
    }
  }

  /// Discovers a paired Android device's advertised On/Off server endpoints.
  ///
  /// Requires the registered general SDK host and no active frontend lease.
  /// Reads Descriptor attributes from [nodeId]; failures are not an empty result
  /// and results are not cached. This operation never commands or pairs devices.
  /// Throws [ArgumentError] for an invalid operational [nodeId].
  static Future<List<int>> androidOnOffEndpoints({
    required BigInt nodeId,
  }) async {
    _validateNodeId(nodeId);
    await ensureRustInitialized();
    try {
      return List<int>.unmodifiable(
        await native.matterHostAndroidOnOffEndpoints(nodeId: nodeId),
      );
    } catch (error, stack) {
      Error.throwWithStackTrace(
        StateError('Could not discover Android Matter endpoints: $error'),
        stack,
      );
    }
  }

  /// Attaches an explicitly supplied typed transport.
  OmnixMatterHost.fromTransport(OmnixMatterHostTransport transport)
    : _transport = transport;

  final OmnixMatterHostTransport _transport;
  bool _busy = false;
  Future<void>? _closing;

  /// Opens an explicitly selected Windows software-light qualification session.
  ///
  /// Requires `matter_backend: windows_qualification` and Windows. The caller
  /// must verify [bundle] provenance and provide an empty private [storage]
  /// directory. No global runtime, alternate platform or simulator fallback
  /// is used. This is not real-device commissioning or Android registration.
  static Future<OmnixMatterHost> openWindowsFixture({
    required String bundle,
    required String storage,
  }) async {
    await ensureRustInitialized();
    final session = await native.matterHostOpenWindowsFixture(
      bundle: bundle,
      storage: storage,
    );
    return OmnixMatterHost.fromTransport(_NativeHostTransport(session));
  }

  /// Attaches to an already commissioned Android device through a registered host.
  ///
  /// Requires `matter_backend: android_host`. The application registers its
  /// process-scoped Java owner before calling this method; no Flutter channel,
  /// SDK download or commissioning is implemented by this Dart API. [nodeId]
  /// is an operational unsigned 64-bit ID and [endpoint] is a non-root endpoint.
  /// Closing detaches this frontend, not the SDK's process-owned native state.
  /// Throws [ArgumentError] if either target identifier is out of range.
  static Future<OmnixMatterHost> openAndroid({
    required BigInt nodeId,
    required int endpoint,
  }) async {
    _validateTarget(nodeId, endpoint);
    await ensureRustInitialized();
    final session = await native.matterHostOpenAndroid(
      nodeId: nodeId,
      endpoint: endpoint,
    );
    return OmnixMatterHost.fromTransport(_NativeHostTransport(session));
  }

  /// Reconnects to an already commissioned Windows Matter.js device.
  ///
  /// Requires `matter_backend: windows_controller` and a verified portable
  /// [bundle] containing Node, the controller scripts and their dependencies.
  /// The host supplies an existing private [storage] directory and an authorized
  /// [nodeId]/[endpoint]. No commissioning or simulator fallback is performed.
  /// Rust holds an exclusive fabric lock until the child process is stopped.
  /// This integration still requires real-device and distribution qualification.
  /// Throws [ArgumentError] if either target identifier is out of range.
  static Future<OmnixMatterHost> openWindows({
    required String bundle,
    required String storage,
    required BigInt nodeId,
    required int endpoint,
  }) async {
    _validateTarget(nodeId, endpoint);
    await ensureRustInitialized();
    final session = await native.matterHostOpenWindowsController(
      bundle: bundle,
      storage: storage,
      nodeId: nodeId,
      endpoint: endpoint,
    );
    return OmnixMatterHost.fromTransport(_NativeHostTransport(session));
  }

  Future<T> _run<T>(Future<T> Function() operation) async {
    if (_closing != null) throw StateError('Matter host is closed.');
    if (_busy) throw StateError('Matter host is busy.');
    _busy = true;
    try {
      return await operation();
    } finally {
      _busy = false;
    }
  }

  /// Sends an On/Off command through the Rust-owned host session.
  Future<void> setOnOff({required bool on}) =>
      _run(() => _transport.setOnOff(on));

  /// Reads the device attribute independently of command acknowledgement.
  Future<bool> readOnOff() => _run(_transport.readOnOff);

  /// Closes the frontend once and propagates shutdown failure.
  ///
  /// Waits for repeated close callers, but rejects closing during an active
  /// command. Further commands are rejected even if shutdown fails.
  Future<void> close() {
    final pending = _closing;
    if (pending != null) return pending;
    if (_busy) return Future.error(StateError('Matter host is busy.'));
    return _closing = Future<void>.sync(_transport.close);
  }
}

final class _NativeHostTransport implements OmnixMatterHostTransport {
  _NativeHostTransport(this.session);
  final native.MatterHostSession session;

  @override
  Future<void> setOnOff(bool on) => session.setOnOff(on_: on);

  @override
  Future<bool> readOnOff() => session.readOnOff();

  @override
  Future<void> close() async {
    try {
      await session.close();
    } finally {
      session.dispose();
    }
  }
}
