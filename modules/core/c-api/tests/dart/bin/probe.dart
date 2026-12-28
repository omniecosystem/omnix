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
  var model = core.omnix_model_open(
    text(args[1]),
    args.length == 4 ? text(args[3]) : nullptr,
    2048,
    false,
    false,
    error,
  );
  check();
  Pointer<OmnixConversation> chat = nullptr;
  String snapshot() {
    final value = core.omnix_conversation_export(chat, error);
    check();
    return takeString(value);
  }

  void success(int status) {
    check();
    if (status != 0) throw StateError('Expected successful operation');
  }

  try {
    final id = core.omnix_model_provider_id(model, error);
    check();
    final actual = takeString(id);
    if (actual != args[2]) throw StateError('Unexpected provider: $actual');
    chat = core.omnix_conversation_open(model, nullptr, 256, error);
    check();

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
      bool onText(Pointer<Void> _, Pointer<Uint8> data, int length) {
        chunks.add(utf8.decode(data.asTypedList(length)));
        if (external && chunks.length == 1) firstChunk.send(null);
        return turn != Turn.callbackStop;
      }

      final callback =
          NativeCallable<
            Bool Function(Pointer<Void>, Pointer<Uint8>, Size)
          >.isolateLocal(onText, exceptionalReturn: false);
      final events =
          NativeCallable<
            Bool Function(Pointer<Void>, Uint32, Pointer<Uint8>, Size)
          >.isolateLocal((
            Pointer<Void> user,
            int kind,
            Pointer<Uint8> data,
            int length,
          ) {
            if (kind == 0) return onText(user, data, length);
            return kind == 1 || kind == 2;
          }, exceptionalReturn: false);
      final token = external
          ? Pointer<OmnixCancellation>.fromAddress(address)
          : core.omnix_cancellation_new();
      try {
        final status = turn != Turn.callbackStop
            ? core.omnix_conversation_send_events_on_caller(
                chat,
                part,
                1,
                token,
                events.nativeFunction,
                nullptr,
                error,
              )
            : core.omnix_conversation_send_on_caller(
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
        if (turn == Turn.complete) {
          final saved = snapshot();
          final messages = jsonDecode(saved)['messages'] as List;
          if (messages.length != 2 ||
              messages.first[1] != input ||
              (messages.last[1] as String).trim() != chunks.join().trim()) {
            throw StateError('Exported history differs from completed turn');
          }
          core.omnix_conversation_close(chat);
          chat = core.omnix_conversation_open(model, nullptr, 256, error);
          check();
          core.omnix_model_close(model);
          model = nullptr;
          success(
            core.omnix_conversation_restore(chat, text(saved), -1, error),
          );
          success(
            core.omnix_conversation_reconfigure(chat, 128, nullptr, error),
          );
          final invalid = arena<OmnixSampling>()..ref.top_p = 2;
          final rejected = core.omnix_conversation_reconfigure(
            chat,
            128,
            invalid,
            error,
          );
          if (rejected != -1 || error.value == nullptr) {
            throw StateError('Invalid sampler accepted');
          }
          takeString(error.value);
          error.value = nullptr;
          if (snapshot() != saved) throw StateError('History changed');
          print('${args[2]} restored and reconfigured');
        }
        print(
          '${args[2]} ${turn.name} status=$status chunks=${chunks.length} ${chunks.join()}',
        );
      } finally {
        events.close();
        callback.close();
        if (!external) core.omnix_cancellation_free(token);
      }
    }
  } finally {
    core.omnix_conversation_close(chat);
    core.omnix_model_close(model);
  }
});
