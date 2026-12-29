// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:ffi';

import 'package:ffi/ffi.dart';

import '../sampling.dart';
import '../message.dart';
import '../output.dart';
import 'core.g.dart';
import 'native_call.dart';

part 'conversation_calls.dart';

typedef ModelOptions = ({
  String path,
  String? library,
  String? cache,
  int context,
  bool images,
  bool audio,
  bool shared,
});

/// Native handles stay on one worker. Rust decides which opens can share.
final class ModelRegistry {
  ModelRegistry(this._api) : _pool = _api.omnix_model_pool_new();
  final CoreBindings _api;
  final Pointer<OmnixModelPool> _pool;
  final _models = <BigInt, Pointer<OmnixModel>>{};
  final _sessions = <BigInt, Pointer<OmnixConversation>>{};
  BigInt _next = BigInt.zero;

  BigInt _id() => _next += BigInt.one;

  Pointer<Char> _text(Arena arena, String? value) {
    if (value == null) return nullptr;
    if (value.contains('\x00')) throw ArgumentError('Embedded null byte.');
    return value.toNativeUtf8(allocator: arena).cast();
  }

  int count() => using((arena) {
    final error = arena<Pointer<Char>>();
    final count = _api.omnix_model_pool_count(_pool, error);
    checkError(_api, error);
    return count;
  });

  (BigInt, String) open(ModelOptions options) => using((arena) {
    final o = options;
    if (o.context < 128 || o.context > 0x7fffffff) {
      throw ArgumentError('Invalid context size.');
    }
    final path = _text(arena, o.path);
    final cache = _text(arena, o.cache);
    final error = arena<Pointer<Char>>();
    final model = _api.omnix_model_open_configured(
      o.shared ? _pool : nullptr,
      _text(arena, o.library),
      path,
      cache,
      o.context,
      o.images,
      o.audio,
      error,
    );
    checkError(_api, error);
    if (model == nullptr) throw StateError('Model did not open.');
    try {
      final name = _api.omnix_model_provider_id(model, error);
      checkError(_api, error);
      final provider = takeString(_api, name);
      final id = _id();
      _models[id] = model;
      return (id, provider);
    } catch (_) {
      _api.omnix_model_close(model);
      rethrow;
    }
  });

  BigInt start(
    BigInt id,
    String? prompt,
    int tokens,
    String? sampling,
    bool thinking,
  ) => using((arena) {
    final model = _models[id];
    if (model == null) throw StateError('Unknown model handle.');
    if (tokens <= 0 || tokens > 0x7fffffff) {
      throw ArgumentError('Invalid output limit.');
    }
    final error = arena<Pointer<Char>>();
    final session = _api.omnix_conversation_open_with_sampling(
      model,
      _text(arena, prompt),
      tokens,
      _sampling(arena, sampling),
      error,
    );
    checkError(_api, error);
    if (session == nullptr) throw StateError('Conversation did not open.');
    if (thinking) {
      try {
        _api.omnix_conversation_set_thinking(session, true, error);
        checkError(_api, error);
      } catch (_) {
        _api.omnix_conversation_close(session);
        rethrow;
      }
    }
    final key = _id();
    _sessions[key] = session;
    return key;
  });

  void closeModel(BigInt id) {
    final handle = _models.remove(id);
    if (handle != null) _api.omnix_model_close(handle);
  }

  void closeConversation(BigInt id) {
    final handle = _sessions.remove(id);
    if (handle != null) _api.omnix_conversation_close(handle);
  }

  void dispose() {
    for (final handle in _sessions.values) {
      _api.omnix_conversation_close(handle);
    }
    for (final handle in _models.values) {
      _api.omnix_model_close(handle);
    }
    _api.omnix_model_pool_close(_pool);
  }
}
