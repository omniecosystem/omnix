// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'embedding_input.dart';
import 'ffi/encoder_stub.dart' if (dart.library.ffi) 'ffi/encoder_worker.dart';

export 'embedding_input.dart';

/// A Rust-owned CPU encoder with serialized requests and explicit disposal.
final class OmnixEmbeddingModel {
  OmnixEmbeddingModel._(this._worker);
  final EncoderWorker _worker;

  /// The weights, tokenizer and convention fingerprint.
  String get profile => _worker.profile;

  /// The final vector width.
  int get dimension => _worker.dimension;

  /// The encoder input width, including prefixes and special tokens.
  int get sequenceLength => _worker.sequenceLength;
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
    return OmnixEmbeddingModel._(
      await EncoderWorker.open(modelPath, tokenizerPath, convention),
    );
  }

  /// Encodes text using the document or query task without truncation.
  Future<List<double>> generateEmbedding(
    String text, {
    required bool document,
  }) {
    return _enqueue(
      () => _worker.generate([OmnixEmbeddingInput.text(text)], document),
    );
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
    return _enqueue(() => _worker.generate(parts, document));
  }

  Future<List<double>> _enqueue(Future<List<double>> Function() operation) {
    if (_closing != null) return Future.error(StateError('Encoder closed.'));
    final pending = _tail.then((_) => operation());
    _tail = pending.then<void>((_) {}, onError: (Object _, StackTrace _) {});
    return pending;
  }

  /// Drains accepted work and releases the native encoder once.
  Future<void> close() => _closing ??= _tail.then((_) => _worker.close());
}
