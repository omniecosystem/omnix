// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';

import '../core_transport.dart';
import '../message.dart';
import '../output.dart';
import 'model_worker.dart';

/// Opt-in native transport. One owner keeps the worker alive until all
/// models and conversations have closed.
final class FfiCoreTransport
    implements
        OmnixCoreSharedTransport,
        OmnixCoreThinkingTransport,
        OmnixCoreThinkingConfigurationTransport,
        OmnixCoreThinkingRestorationTransport,
        OmnixCoreReconfigurationTransport,
        OmnixCoreSamplingTransport,
        OmnixCoreHistoryTransport {
  FfiCoreTransport._(this._worker);
  final ModelWorker _worker;

  static Future<FfiCoreTransport> open(String library) async =>
      FfiCoreTransport._(await ModelWorker.spawn(library));

  Future<void> close() => _worker.close();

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
  }) async {
    final (id, _) = await _worker.open((
      path: path,
      library: library,
      cache: cache,
      context: context,
      images: images,
      audio: audio,
      shared: shared,
    ));
    return id;
  }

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
  Future<int> sharedModelCount() => _worker.count();
  @override
  Future<void> closeModel(BigInt id) => _worker.closeModel(id);
  @override
  Future<void> closeConversation(BigInt id) => _worker.closeConversation(id);
  @override
  Future<BigInt> startConversation(BigInt id, String? prompt, int tokens) =>
      _worker.start(id, prompt, tokens);
  @override
  Future<BigInt> startSampledConversation(
    BigInt id,
    String? prompt,
    int tokens,
    String sampling,
  ) => _worker.start(id, prompt, tokens, sampling: sampling);
  @override
  Future<BigInt> startThinkingConversation(
    BigInt id,
    String? prompt,
    int tokens,
    String? sampling,
  ) => _worker.start(id, prompt, tokens, sampling: sampling, thinking: true);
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
