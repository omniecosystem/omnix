// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:typed_data';

import 'embedding_input.dart';
import 'ffi/encoder_stub.dart' if (dart.library.ffi) 'ffi/encoder_worker.dart';
import 'rust/api/embedding.dart' as native;
import 'rust_initialization.dart';

export 'embedding_input.dart';

/// The explicitly selected tokenizer and task convention.
enum OmnixEmbeddingConvention {
  gemma,
  legacyGecko,
  embeddingGemma2,
  embeddingGemma2Multimodal,
}

/// A Rust-owned CPU encoder with serialized requests and explicit disposal.
final class OmnixEmbeddingModel {
  OmnixEmbeddingModel._(
    this._handle,
    this._worker,
    this.profile,
    this.dimension,
    this.sequenceLength,
  ) : assert((_handle == null) != (_worker == null));
  final BigInt? _handle;
  final EncoderWorker? _worker;

  /// The weights, tokenizer and convention fingerprint.
  final String profile;

  /// The final vector width.
  final int dimension;

  /// The encoder input width, including prefixes and special tokens.
  final int sequenceLength;
  Future<void> _tail = Future.value();
  Future<void>? _closing;

  /// Opens trusted immutable local files with the selected bundled runtime.
  ///
  /// Tensor encoders require `omnix_core.embeddings: true` and [tokenizerPath].
  /// [OmnixEmbeddingConvention.embeddingGemma2] instead uses its bundled
  /// tokenizer and requires `omnix_core.embedding_engine: true`.
  /// [OmnixEmbeddingConvention.embeddingGemma2Multimodal] additionally requires
  /// the full bundle and explicitly enables CPU vision/audio encoders.
  /// Both require an explicit `litertlm` runtime selection. Windows CPU is
  /// the currently qualified target. No model is downloaded by this method.
  static Future<OmnixEmbeddingModel> open({
    required String modelPath,
    String tokenizerPath = '',
    required OmnixEmbeddingConvention convention,
  }) async {
    // Maintainer qualification only. Published builds retain the current
    // bridge until their Native Assets include the new ABI.
    const library = String.fromEnvironment('OMNIX_CORE_FFI_LIBRARY');
    if (library.isNotEmpty &&
        (convention == OmnixEmbeddingConvention.embeddingGemma2 ||
            convention == OmnixEmbeddingConvention.embeddingGemma2Multimodal)) {
      final worker = await EncoderWorker.open(
        library,
        modelPath,
        convention == OmnixEmbeddingConvention.embeddingGemma2Multimodal,
      );
      return OmnixEmbeddingModel._(
        null,
        worker,
        worker.profile,
        worker.dimension,
        8192,
      );
    }
    await ensureRustInitialized();
    final info = await native.embeddingOpen(
      model: modelPath,
      tokenizer: tokenizerPath,
      convention: switch (convention) {
        OmnixEmbeddingConvention.gemma => 'gemma',
        OmnixEmbeddingConvention.legacyGecko => 'gecko-legacy',
        OmnixEmbeddingConvention.embeddingGemma2 => 'gemma2',
        OmnixEmbeddingConvention.embeddingGemma2Multimodal =>
          'gemma2-multimodal',
      },
    );
    return OmnixEmbeddingModel._(
      info.handle,
      null,
      info.profile,
      info.dimension,
      info.sequenceLength,
    );
  }

  /// Encodes text using the document or query task without truncation.
  Future<List<double>> generateEmbedding(
    String text, {
    required bool document,
  }) {
    return _enqueue(() async {
      final worker = _worker;
      if (worker != null) {
        return worker.generate([OmnixEmbeddingInput.text(text)], document);
      }
      return (await native.embeddingGenerate(
        handle: _handle!,
        text: text,
        document: document,
      )).toList();
    });
  }

  /// Encodes ordered inputs into one normalized vector without dropping media.
  ///
  /// Media requires the full model and the explicit multimodal convention.
  /// Unsupported encoders reject the request. No files are opened by this call.
  Future<List<double>> generateMultimodalEmbedding(
    List<OmnixEmbeddingInput> inputs, {
    required bool document,
  }) {
    if (_closing != null) return Future.error(StateError('Encoder closed.'));
    final parts = List<OmnixEmbeddingInput>.of(inputs, growable: false);
    return _enqueue(() async {
      final worker = _worker;
      if (worker != null) return worker.generate(parts, document);
      return (await native.embeddingGenerateMultimodal(
        handle: _handle!,
        parts: [
          for (final part in parts)
            native.EmbeddingPart(
              kind: part.kind,
              text: part.text,
              bytes: part.bytes ?? Uint8List(0),
            ),
        ],
        document: document,
      )).toList();
    });
  }

  Future<List<double>> _enqueue(Future<List<double>> Function() operation) {
    if (_closing != null) return Future.error(StateError('Encoder closed.'));
    final pending = _tail.then((_) => operation());
    _tail = pending.then<void>((_) {}, onError: (Object _, StackTrace _) {});
    return pending;
  }

  /// Drains accepted work and releases the native encoder once.
  Future<void> close() => _closing ??= _tail.then(
    (_) => _worker?.close() ?? native.embeddingClose(handle: _handle!),
  );
}
