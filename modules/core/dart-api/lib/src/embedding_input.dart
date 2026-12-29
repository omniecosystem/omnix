// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:typed_data';

/// The explicitly selected tokenizer and task convention.
enum OmnixEmbeddingConvention {
  gemma,
  legacyGecko,
  embeddingGemma2,
  embeddingGemma2Multimodal,
}

/// An ordered text or encoded media input supplied by the host.
///
/// Video containers must be decoded into frame images by the host. Image and
/// admitted images are PNG/JPEG (up to 8 MB each); audio is mono 16 kHz PCM16 WAV
/// (up to 60 seconds each). Requests contain at most 128 parts and 64 MB total.
/// Longer recordings must be chunked by the host. Limits are admission bounds,
/// not a promise that every input fits the model's context.
final class OmnixEmbeddingInput {
  const OmnixEmbeddingInput.text(this.text) : kind = 'text', bytes = null;
  OmnixEmbeddingInput.image(Uint8List data)
    : kind = 'image',
      text = '',
      bytes = Uint8List.fromList(data).asUnmodifiableView();
  OmnixEmbeddingInput.audio(Uint8List data)
    : kind = 'audio',
      text = '',
      bytes = Uint8List.fromList(data).asUnmodifiableView();
  final String kind;
  final String text;
  final Uint8List? bytes;
}
