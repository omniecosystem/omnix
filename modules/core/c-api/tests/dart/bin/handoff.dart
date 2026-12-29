// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:ffi';

import 'package:core_abi_probe/src/core.g.dart';
import 'package:ffi/ffi.dart';

void main(List<String> args) => using((arena) {
  if (args.length != 4)
    throw ArgumentError('Expected library, GGUF, LiteRT-LM and cache paths');
  final core = Core(DynamicLibrary.open(args.first));
  final error = arena<Pointer<Char>>();
  Pointer<Char> text(String s) => s.toNativeUtf8(allocator: arena).cast();
  String take(Pointer<Char> pointer) {
    try {
      return pointer.cast<Utf8>().toDartString();
    } finally {
      core.omnix_string_free(pointer);
    }
  }

  void check() {
    if (error.value != nullptr) throw StateError(take(error.value));
  }

  String turn(int index, String input, String? history) {
    final model = core.omnix_model_open(
      text(args[index]),
      index == 2 ? text(args[3]) : nullptr,
      2048,
      false,
      false,
      error,
    );
    check();
    Pointer<OmnixConversation> chat = nullptr;
    try {
      final id = core.omnix_model_provider_id(model, error);
      check();
      final provider = take(id);
      chat = core.omnix_conversation_open(model, nullptr, 64, error);
      check();
      String export() {
        final value = core.omnix_conversation_export(chat, error);
        check();
        return take(value);
      }

      if (history != null) {
        final status = core.omnix_conversation_restore(
          chat,
          text(history),
          -1,
          error,
        );
        check();
        if (status != 0 || export() != history)
          throw StateError('Restore mismatch');
      }
      final part = arena<OmnixPart>();
      part.ref
        ..kind = 0
        ..data = text(input).cast()
        ..size = utf8.encode(input).length;
      final output = StringBuffer();
      final callback =
          NativeCallable<
            Bool Function(Pointer<Void>, Pointer<Uint8>, Size)
          >.isolateLocal((Pointer<Void> _, Pointer<Uint8> data, int size) {
            output.write(utf8.decode(data.asTypedList(size)));
            return true;
          }, exceptionalReturn: false);
      final token = core.omnix_cancellation_new();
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
        if (status != 0 || output.isEmpty) throw StateError('Incomplete turn');
      } finally {
        core.omnix_cancellation_free(token);
        callback.close();
      }
      final saved = export();
      final messages = jsonDecode(saved)['messages'] as List;
      if (messages.length != (history == null ? 2 : 4))
        throw StateError('Lost history');
      print('$provider (${messages.length} messages) $output');
      if (history != null &&
          !output.toString().toLowerCase().contains('clover'))
        throw StateError('Pet name missing in follow-up');
      return saved;
    } finally {
      core.omnix_conversation_close(chat);
      core.omnix_model_close(model);
    }
  }

  final saved = turn(
    1,
    'My pet rabbit is named Clover. What kind of animal is my pet? Answer in one word.',
    null,
  );
  turn(2, 'What is my pet named? Reply with only the name.', saved);
});
