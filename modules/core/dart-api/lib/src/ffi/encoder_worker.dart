// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:async';
import 'dart:isolate';

import '../embedding_input.dart';
import 'encoder.dart';

typedef _Start = (SendPort, String, String, String, OmnixEmbeddingConvention);
typedef _Request = (List<OmnixEmbeddingInput>, bool);
typedef _Ready = (SendPort, String, int, int);

/// One serialized channel per encoder. Only copied values leave the worker.
final class EncoderWorker {
  EncoderWorker._(
    this._responses,
    this._requests,
    this.profile,
    this.dimension,
    this.sequenceLength,
  );

  final StreamIterator<dynamic> _responses;
  final SendPort _requests;
  final String profile;
  final int dimension;
  final int sequenceLength;

  static Future<EncoderWorker> open(
    String library,
    String model,
    String tokenizer,
    OmnixEmbeddingConvention convention,
  ) async {
    final port = ReceivePort();
    final responses = StreamIterator<dynamic>(port);
    try {
      await Isolate.spawn<_Start>(
        _serve,
        (port.sendPort, library, model, tokenizer, convention),
        debugName: 'Omnix encoder',
        onExit: port.sendPort,
        onError: port.sendPort,
      );
      final (requests, profile, dimension, sequenceLength) =
          await _read(responses) as _Ready;
      return EncoderWorker._(
        responses,
        requests,
        profile,
        dimension,
        sequenceLength,
      );
    } catch (_) {
      port.close();
      rethrow;
    }
  }

  static Future<Object> _read(StreamIterator<dynamic> responses) async {
    if (!await responses.moveNext() || responses.current == null) {
      throw StateError('Encoder worker exited unexpectedly.');
    }
    final result = responses.current;
    if (result case (bool invalid, String message)) {
      if (invalid) throw ArgumentError(message);
      throw StateError(message);
    }
    if (result is List && result is! List<double>) {
      throw StateError(result.first.toString());
    }
    return result as Object;
  }

  Future<List<double>> generate(
    List<OmnixEmbeddingInput> inputs,
    bool document,
  ) async {
    _requests.send((inputs, document));
    return await _read(_responses) as List<double>;
  }

  Future<void> close() async {
    try {
      _requests.send(null);
      await _read(_responses);
    } finally {
      await _responses.cancel();
    }
  }

  static Future<void> _serve(_Start start) async {
    final (reply, library, path, tokenizer, convention) = start;
    final requests = ReceivePort();
    try {
      final encoder = Encoder.open(library, path, tokenizer, convention);
      try {
        reply.send((
          requests.sendPort,
          encoder.profile,
          encoder.dimension,
          encoder.sequenceLength,
        ));
        await for (final request in requests) {
          if (request == null) break;
          final (parts, document) = request as _Request;
          try {
            reply.send(encoder.generate(parts, document));
          } catch (e) {
            reply.send((e is ArgumentError, e.toString()));
          }
        }
      } finally {
        encoder.close();
      }
      reply.send(true);
    } catch (e) {
      reply.send((e is ArgumentError, e.toString()));
    } finally {
      requests.close();
    }
  }
}
