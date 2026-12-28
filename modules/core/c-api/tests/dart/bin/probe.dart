// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:ffi';
import 'dart:isolate';

import 'package:core_abi_probe/src/core.g.dart';
import 'package:ffi/ffi.dart';

Future<void> main(List<String> args) async {
  if (args.length != 3 && args.length != 4) {
    throw ArgumentError(
      'Expected library, model, provider ID and optional cache directory',
    );
  }
  final core = Core(DynamicLibrary.open(args[0]));
  final stop = core.omnix_cancellation_new();
  final firstChunk = RawReceivePort((_) => core.omnix_cancel(stop));
  try {
    await runWorker(args, stop.address, firstChunk.sendPort);
  } finally {
    firstChunk.close();
    core.omnix_cancellation_free(stop);
  }
}

// Pass only sendable values to the worker. The caller owns the stop handle
// until the synchronous native send has drained and the worker has exited.
Future<void> runWorker(List<String> args, int address, SendPort firstChunk) =>
    Isolate.run(() => probe(args, address, firstChunk));

enum Turn { complete, callbackStop, externalStop }

void probe(List<String> args, int address, SendPort firstChunk) => using((
  arena,
) {
  final core = Core(DynamicLibrary.open(args[0]));
  final error = arena<Pointer<Char>>();
  String takeString(Pointer<Char> value) {
    try {
      return value.cast<Utf8>().toDartString();
    } finally {
      core.omnix_string_free(value);
    }
  }

  void check() {
    if (error.value != nullptr) throw StateError(takeString(error.value));
  }

  Pointer<Char> text(String value) =>
      value.toNativeUtf8(allocator: arena).cast();
  final model = core.omnix_model_open(
    text(args[1]),
    args.length == 4 ? text(args[3]) : nullptr,
    2048,
    false,
    false,
    error,
  );
  check();
  final Pointer<OmnixConversation> chat;
  try {
    final id = core.omnix_model_provider_id(model, error);
    check();
    final actual = takeString(id);
    if (actual != args[2]) throw StateError('Unexpected provider: $actual');
    chat = core.omnix_conversation_open(model, nullptr, 256, error);
    check();
  } finally {
    core.omnix_model_close(model);
  }
  try {
    for (final turn in Turn.values) {
      final stop = turn != Turn.complete;
      final external = turn == Turn.externalStop;
      final input = stop
          ? 'Write a long story about a train.'
          : 'What is the capital of France? Answer in one word.';
      final part = arena<OmnixPart>();
      part.ref
        ..kind = 0
        ..data = text(input).cast()
        ..size = utf8.encode(input).length;
      final chunks = <String>[];
      final callback =
          NativeCallable<
            Bool Function(Pointer<Void>, Pointer<Uint8>, Size)
          >.isolateLocal((Pointer<Void> _, Pointer<Uint8> data, int length) {
            chunks.add(utf8.decode(data.asTypedList(length)));
            if (external && chunks.length == 1) firstChunk.send(null);
            return turn != Turn.callbackStop;
          }, exceptionalReturn: false);
      final token = external
          ? Pointer<OmnixCancellation>.fromAddress(address)
          : core.omnix_cancellation_new();
      try {
        final status = core.omnix_conversation_send_on_caller(
          chat,
          part,
          1,
          token,
          callback.nativeFunction,
          nullptr,
          error,
        );
        check();
        if (chunks.join().isEmpty ||
            status != (stop ? 1 : 0) ||
            (turn == Turn.callbackStop && chunks.length != 1)) {
          throw StateError(
            'Unexpected status $status after ${chunks.length} chunks',
          );
        }
        print(
          '${args[2]} ${turn.name} status=$status chunks=${chunks.length} ${chunks.join()}',
        );
      } finally {
        callback.close();
        if (!external) core.omnix_cancellation_free(token);
      }
    }
  } finally {
    core.omnix_conversation_close(chat);
  }
});
