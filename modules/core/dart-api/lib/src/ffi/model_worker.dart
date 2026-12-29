// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:async';
import 'dart:ffi';
import 'dart:isolate';

import '../message.dart';
import '../output.dart';
import 'core.g.dart';
import 'model_registry.dart';
import 'native_call.dart';

enum _Op {
  open,
  count,
  start,
  history,
  configure,
  thinking,
  send,
  closeModel,
  closeConversation,
}

/// One pool per worker. Serialize requests, including shutdown, so concurrent
/// callers cannot race native releases or consume another caller's response.
final class ModelWorker {
  ModelWorker._(this._port, this._replies, this._commands, this._api);
  final CoreBindings _api;
  final _active = <BigInt, Pointer<OmnixCancellation>>{};
  final ReceivePort _port;
  final StreamIterator<dynamic> _replies;
  final SendPort _commands;
  Future<void> _tail = Future.value();
  Future<void>? _closing;

  static Future<ModelWorker> spawn(String library) async {
    final port = ReceivePort();
    final replies = StreamIterator<dynamic>(port);
    try {
      await Isolate.spawn(
        _serve,
        (library, port.sendPort),
        debugName: 'Omnix models',
        onExit: port.sendPort,
        onError: port.sendPort,
      );
      return ModelWorker._(
        port,
        replies,
        await _read(replies) as SendPort,
        loadCore(library),
      );
    } catch (_) {
      port.close();
      rethrow;
    }
  }

  static Future<Object> _read(StreamIterator<dynamic> replies) async {
    if (!await replies.moveNext() || replies.current == null) {
      await replies.cancel();
      throw StateError('Model worker stopped.');
    }
    final value = replies.current;
    if (value case (bool invalid, String message)) {
      if (invalid) throw ArgumentError(message);
      throw StateError(message);
    }
    if (value is List) {
      await replies.cancel();
      throw StateError(value.first.toString());
    }
    return value as Object;
  }

  Future<T> _call<T>(
    _Op? op, [
    Object? args,
    void Function(OmnixCoreOutput)? emit,
  ]) {
    if (_closing != null) {
      return Future.error(StateError('Closed model worker.'));
    }
    final result = _tail.then((_) async {
      _commands.send((op, args));
      while (true) {
        final reply = await _read(_replies);
        if (reply is OmnixCoreOutput) {
          emit!(reply);
        } else {
          return reply as T;
        }
      }
    });
    _tail = result.then<void>((_) {}, onError: (Object _) {});
    return result;
  }

  Future<(BigInt, String)> open(ModelOptions options) =>
      _call(_Op.open, options);
  Future<int> count() => _call(_Op.count);
  Future<BigInt> start(
    BigInt id,
    String? prompt,
    int tokens, {
    String? sampling,
    bool thinking = false,
  }) => _call(_Op.start, (id, prompt, tokens, sampling, thinking));
  Future<String> history(BigInt id, String? snapshot, {bool? thinking}) =>
      _call(_Op.history, (id, snapshot, thinking));
  Future<void> configure(BigInt id, int tokens, String? sampling) =>
      _call<bool>(_Op.configure, (id, tokens, sampling));
  Future<void> setThinking(BigInt id, bool enabled) =>
      _call<bool>(_Op.thinking, (id, enabled));

  void cancel(BigInt id) {
    final token = _active[id];
    if (token != null) _api.omnix_cancel(token);
  }

  Stream<OmnixCoreOutput> send(BigInt id, List<OmnixInputPart> parts) {
    final output = StreamController<OmnixCoreOutput>();
    bool ownsTurn = false;
    output.onListen = () async {
      try {
        if (_active.containsKey(id)) throw StateError('Conversation busy.');
        final token = _api.omnix_cancellation_new();
        if (token == nullptr) throw StateError('Cannot allocate cancellation.');
        _active[id] = token;
        ownsTurn = true;
        try {
          await _call<bool>(_Op.send, (id, parts, token.address), output.add);
        } finally {
          ownsTurn = false;
          _active.remove(id);
          _api.omnix_cancellation_free(token);
        }
      } catch (e, stack) {
        output.addError(e, stack);
      } finally {
        unawaited(output.close());
      }
    };
    output.onCancel = () {
      if (ownsTurn) cancel(id);
    };
    return output.stream;
  }

  Future<void> closeModel(BigInt id) => _call<bool>(_Op.closeModel, id);
  Future<void> closeConversation(BigInt id) =>
      _call<bool>(_Op.closeConversation, id);
  Future<void> close() =>
      _closing ??= _call<bool>(null).whenComplete(_port.close);

  static Future<void> _serve((String, SendPort) setup) async {
    final (library, reply) = setup;
    final registry = ModelRegistry(loadCore(library));
    final commands = ReceivePort();
    try {
      reply.send(commands.sendPort);
      await for (final command in commands) {
        final (op, args) = command as (_Op?, Object?);
        if (op == null) break;
        try {
          switch (op) {
            case _Op.open:
              reply.send(registry.open(args as ModelOptions));
            case _Op.count:
              reply.send(registry.count());
            case _Op.start:
              final (id, prompt, tokens, sampling, thinking) =
                  args as (BigInt, String?, int, String?, bool);
              reply.send(
                registry.start(id, prompt, tokens, sampling, thinking),
              );
            case _Op.history:
              final (id, snapshot, thinking) = args as (BigInt, String?, bool?);
              reply.send(registry.history(id, snapshot, thinking));
            case _Op.configure:
              final (id, tokens, sampling) = args as (BigInt, int, String?);
              registry.configure(id, tokens, sampling);
              reply.send(true);
            case _Op.thinking:
              final (id, enabled) = args as (BigInt, bool);
              registry.setThinking(id, enabled);
              reply.send(true);
            case _Op.send:
              final (id, parts, address) =
                  args as (BigInt, List<OmnixInputPart>, int);
              registry.send(id, parts, address, reply.send);
              reply.send(true);
            case _Op.closeModel:
              registry.closeModel(args as BigInt);
              reply.send(true);
            case _Op.closeConversation:
              registry.closeConversation(args as BigInt);
              reply.send(true);
          }
        } catch (e) {
          reply.send((e is ArgumentError, e.toString()));
        }
      }
    } finally {
      commands.close();
      registry.dispose();
    }
    reply.send(true);
  }
}
