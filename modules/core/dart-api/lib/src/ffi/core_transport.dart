// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';

import '../core_transport.dart';
import '../message.dart';
import '../output.dart';
import 'model_worker.dart';

OmnixCoreTransport createFfiTransport(String library) =>
    FfiCoreTransport._(library);

/// A single pool per transport. A pending open also keeps the worker alive.
/// Closing the final lease drains the worker and releases its receive port.
final class FfiCoreTransport
    implements
        OmnixCoreSharedTransport,
        OmnixCoreThinkingTransport,
        OmnixCoreThinkingConfigurationTransport,
        OmnixCoreThinkingRestorationTransport,
        OmnixCoreReconfigurationTransport,
        OmnixCoreSamplingTransport,
        OmnixCoreHistoryTransport {
  FfiCoreTransport._(this._library);
  final String _library;
  Future<ModelWorker>? _starting;
  ModelWorker? _active;
  int _leases = 0;
  ModelWorker get _worker =>
      _active ?? (throw StateError('No live Core handles.'));

  Future<BigInt> _retain(Future<BigInt> Function(ModelWorker) acquire) async {
    _leases++;
    try {
      final worker = await (_starting ??= ModelWorker.spawn(_library));
      _active = worker;
      return await acquire(worker);
    } catch (_) {
      await _release();
      rethrow;
    }
  }

  Future<void> _release() async {
    if (--_leases != 0) return;
    final previous = _active;
    _active = null;
    _starting = null;
    await previous?.close();
  }

  @override
  Future<List<String>> supportedPlatforms() async => [Platform.operatingSystem];

  Future<BigInt> _open(
    String path,
    String? library,
    int context, {
    bool images = false,
    bool audio = false,
    bool shared = false,
    String? cache,
  }) => _retain((worker) async {
    final (id, _) = await worker.open((
      path: path,
      library: library,
      cache: cache,
      context: context,
      images: images,
      audio: audio,
      shared: shared,
    ));
    return id;
  });

  @override
  Future<BigInt> loadTrustedModel(String library, String path, int context) =>
      _open(path, library, context);
  @override
  Future<BigInt> loadRoutedModel(String path, String? library, int context) =>
      _open(path, library, context);
  @override
  Future<BigInt> loadMediaModel(
    String path,
    String? library,
    int context,
    bool images,
    bool audio,
  ) => _open(path, library, context, images: images, audio: audio);
  @override
  Future<BigInt> loadConfiguredModel(
    String path,
    String? library,
    int context,
    bool images,
    bool audio,
    String cache,
  ) =>
      _open(path, library, context, images: images, audio: audio, cache: cache);
  @override
  Future<BigInt> loadSharedModel(
    String path,
    String? library,
    int context,
    bool images,
    bool audio,
    String? cache,
  ) => _open(
    path,
    library,
    context,
    images: images,
    audio: audio,
    cache: cache,
    shared: true,
  );
  @override
  Future<int> sharedModelCount() async => await _active?.count() ?? 0;
  @override
  Future<void> closeModel(BigInt id) =>
      _worker.closeModel(id).whenComplete(_release);
  @override
  Future<void> closeConversation(BigInt id) =>
      _worker.closeConversation(id).whenComplete(_release);
  @override
  Future<BigInt> startConversation(BigInt id, String? prompt, int tokens) =>
      _retain((worker) => worker.start(id, prompt, tokens));
  @override
  Future<BigInt> startSampledConversation(
    BigInt id,
    String? prompt,
    int tokens,
    String sampling,
  ) =>
      _retain((worker) => worker.start(id, prompt, tokens, sampling: sampling));
  @override
  Future<BigInt> startThinkingConversation(
    BigInt id,
    String? prompt,
    int tokens,
    String? sampling,
  ) => _retain(
    (worker) =>
        worker.start(id, prompt, tokens, sampling: sampling, thinking: true),
  );
  @override
  Future<void> reconfigureConversation(
    BigInt id,
    int tokens,
    String? sampling,
  ) => _worker.configure(id, tokens, sampling);
  @override
  Future<void> setThinking(BigInt id, bool enabled) =>
      _worker.setThinking(id, enabled);
  @override
  Future<String> conversationHistory(BigInt id, String? snapshot) =>
      _worker.history(id, snapshot);
  @override
  Future<String> restoreThinking(BigInt id, String snapshot, bool enabled) =>
      _worker.history(id, snapshot, thinking: enabled);
  @override
  Stream<OmnixCoreOutput> sendMessageEvents(
    BigInt id,
    List<OmnixInputPart> parts,
  ) => _worker.send(id, parts);
  @override
  Stream<String> sendMessageStream(BigInt id, List<OmnixInputPart> parts) =>
      sendMessageEvents(
        id,
        parts,
      ).where((e) => e.kind == OmnixCoreOutputKind.text).map((e) => e.text);
  @override
  Stream<String> sendStream(BigInt id, String text) =>
      sendMessageStream(id, [OmnixInputPart.text(text)]);
  @override
  Future<String> send(BigInt id, String text) => sendStream(id, text).join();
  @override
  Future<String> sendMessage(BigInt id, List<OmnixInputPart> parts) =>
      sendMessageStream(id, parts).join();
  @override
  Future<void> cancelGeneration(BigInt id) async => _worker.cancel(id);
}
