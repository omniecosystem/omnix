// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:ffi';

import 'package:ffi/ffi.dart';

import '../embedding_input.dart';
import 'core.g.dart';
import 'native_call.dart';

/// Owned exclusively by the worker. No pointers cross an isolate boundary.
final class Encoder {
  Encoder._(
    this._api,
    this._handle,
    this.profile,
    this.dimension,
    this.sequenceLength,
  );

  final CoreBindings _api;
  final Pointer<OmnixEncoder> _handle;
  final String profile;
  final int dimension;
  final int sequenceLength;

  static Encoder open(
    String library,
    String model,
    String tokenizer,
    OmnixEmbeddingConvention convention,
  ) => using((arena) {
    if (model.contains('\x00') || tokenizer.contains('\x00')) {
      throw ArgumentError(
        'Expected an absolute library path and a valid model path.',
      );
    }
    final api = loadCore(library);
    final error = arena<Pointer<Char>>();
    final dimension = arena<Size>();
    final path = model.toNativeUtf8(allocator: arena).cast<Char>();
    final handle = switch (convention) {
      OmnixEmbeddingConvention.gemma ||
      OmnixEmbeddingConvention.legacyGecko => api.omnix_tensor_encoder_open(
        path,
        tokenizer.toNativeUtf8(allocator: arena).cast(),
        convention == OmnixEmbeddingConvention.legacyGecko,
        error,
      ),
      OmnixEmbeddingConvention.embeddingGemma2 ||
      OmnixEmbeddingConvention.embeddingGemma2Multimodal =>
        api.omnix_encoder_open(
          path,
          convention == OmnixEmbeddingConvention.embeddingGemma2Multimodal,
          error,
        ),
    };
    checkError(api, error);
    if (handle == nullptr) throw StateError('Encoder did not open.');
    try {
      final id = api.omnix_encoder_profile(handle, dimension, error);
      checkError(api, error);
      if (id == nullptr) throw StateError('Missing encoder profile.');
      return Encoder._(
        api,
        handle,
        takeString(api, id),
        dimension.value,
        api.omnix_encoder_sequence_length(handle),
      );
    } catch (_) {
      api.omnix_encoder_close(handle);
      rethrow;
    }
  });

  List<double> generate(List<OmnixEmbeddingInput> inputs, bool document) =>
      using((arena) {
        if (inputs.isEmpty || inputs.length > 128) {
          throw ArgumentError('Expected 1 to 128 parts.');
        }
        final parts = arena<OmnixPart>(inputs.length);
        var remaining = 64 * 1024 * 1024;
        for (var i = 0; i < inputs.length; i++) {
          final input = inputs[i];
          final bytes = input.bytes ?? utf8.encode(input.text);
          remaining -= bytes.length;
          if (bytes.isEmpty || remaining < 0) {
            throw ArgumentError('Invalid encoder input size.');
          }
          final data = arena<Uint8>(bytes.length);
          data.asTypedList(bytes.length).setAll(0, bytes);
          parts[i]
            ..kind = switch (input.kind) {
              'text' => 0,
              'image' => 1,
              'audio' => 2,
              _ => throw ArgumentError('Unknown encoder input.'),
            }
            ..data = data
            ..size = bytes.length;
        }
        final output = arena<Float>(dimension);
        final error = arena<Pointer<Char>>();
        final result = _api.omnix_encoder_embed(
          _handle,
          document ? 1 : 0,
          parts,
          inputs.length,
          output,
          dimension,
          error,
        );
        checkError(_api, error);
        if (result != 0) throw StateError('Embedding failed.');
        return output.asTypedList(dimension).toList();
      });

  void close() => _api.omnix_encoder_close(_handle);
}
