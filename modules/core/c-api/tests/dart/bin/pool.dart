// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:ffi';

import 'package:core_abi_probe/src/core.g.dart';
import 'package:ffi/ffi.dart';

void main(List<String> args) => using((arena) {
  if (args.length != 2 && args.length != 3) {
    throw ArgumentError('Expected library, model and optional cache directory');
  }
  final core = Core(DynamicLibrary.open(args.first));
  final error = arena<Pointer<Char>>();
  Pointer<Char> text(String value) =>
      value.toNativeUtf8(allocator: arena).cast();
  final path = text(args[1]);
  final cache = args.length == 3 ? text(args[2]) : nullptr.cast<Char>();
  final pool = core.omnix_model_pool_new();
  void check() {
    if (error.value == nullptr) return;
    final message = error.value.cast<Utf8>().toDartString();
    core.omnix_string_free(error.value);
    throw StateError(message);
  }

  void expectCount(int expected) {
    final count = core.omnix_model_pool_count(pool, error);
    check();
    if (count != expected)
      throw StateError('Expected $expected engines, found $count');
  }

  Pointer<OmnixConversation> open() {
    final model = core.omnix_model_pool_open(
      pool,
      path,
      cache,
      2048,
      false,
      false,
      error,
    );
    check();
    try {
      final session = core.omnix_conversation_open(model, nullptr, 256, error);
      check();
      return session;
    } finally {
      core.omnix_model_close(model);
    }
  }

  int messageCount(Pointer<OmnixConversation> chat) {
    final saved = core.omnix_conversation_export(chat, error);
    check();
    try {
      return (jsonDecode(saved.cast<Utf8>().toDartString())['messages'] as List)
          .length;
    } finally {
      core.omnix_string_free(saved);
    }
  }

  Pointer<OmnixConversation> first = nullptr;
  Pointer<OmnixConversation> second = nullptr;
  try {
    expectCount(0);
    first = open();
    second = open();
    expectCount(1);
    const saved =
        '{"version":1,"messages":[["user","Hello"],["assistant","Hi"]]}';
    final status = core.omnix_conversation_restore(
      first,
      text(saved),
      -1,
      error,
    );
    check();
    if (status != 0 || messageCount(first) != 2 || messageCount(second) != 0) {
      throw StateError('Expected independent conversations');
    }
    core.omnix_conversation_close(first);
    first = nullptr;
    expectCount(1);
    core.omnix_conversation_close(second);
    second = nullptr;
    expectCount(0);
    print(
      'Two sessions, one engine, independent histories, final release verified.',
    );
  } finally {
    core.omnix_conversation_close(first);
    core.omnix_conversation_close(second);
    core.omnix_model_pool_close(pool);
  }
});
