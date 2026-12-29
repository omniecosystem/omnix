// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import '../embedding_input.dart';

abstract interface class EncoderWorker {
  static Future<EncoderWorker> open(
    String library,
    String model,
    String tokenizer,
    OmnixEmbeddingConvention convention,
  ) => throw UnsupportedError('Core native embeddings require Dart FFI.');
  String get profile;
  int get dimension;
  int get sequenceLength;
  Future<List<double>> generate(
    List<OmnixEmbeddingInput> inputs,
    bool document,
  );
  Future<void> close();
}
