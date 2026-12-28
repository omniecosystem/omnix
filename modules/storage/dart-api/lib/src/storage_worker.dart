// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:async';
import 'dart:collection';
import 'dart:isolate';

abstract interface class StorageConnection {
  String request(String operation, String payload);
  void close();
}

/// One worker owns a single serialized connection until close drains the queue.
final class StorageWorker {
  StorageWorker._();
  final _events = ReceivePort();
  final _ready = Completer<SendPort>();
  final _pending = Queue<Completer<String>>();
  late final SendPort _commands;
  Future<void>? _closing;
  bool _exited = false;

  static Future<StorageWorker> start(
    StorageConnection Function() connect,
  ) async {
    final owner = StorageWorker._();
    final reply = owner._events.sendPort;
    owner._events.listen(owner._receive);
    try {
      await Isolate.spawn(
        _serve,
        (reply, connect),
        onError: reply,
        onExit: reply,
        errorsAreFatal: true,
      );
      owner._commands = await owner._ready.future;
      return owner;
    } catch (_) {
      owner._events.close();
      rethrow;
    }
  }

  void _receive(dynamic event) {
    if (event is SendPort) {
      _ready.complete(event);
    } else if (event == null || event is List) {
      _exited = true;
      _events.close();
      final error = StateError(
        event == null ? 'Storage worker exited' : event.first.toString(),
      );
      if (!_ready.isCompleted) _ready.completeError(error);
      while (_pending.isNotEmpty) {
        _pending.removeFirst().completeError(error);
      }
    } else if (event is Exception || event is Error) {
      if (!_ready.isCompleted) {
        _ready.completeError(event as Object);
      } else {
        _pending.removeFirst().completeError(event as Object);
      }
    } else {
      _pending.removeFirst().complete(event as String);
    }
  }

  Future<String> _send((String, String)? command) {
    if (_exited || _closing != null) {
      return Future.error(StateError('Storage worker closed'));
    }
    final result = Completer<String>();
    _pending.add(result);
    _commands.send(command);
    return result.future;
  }

  Future<String> request(String operation, String payload) =>
      _send((operation, payload));
  Future<void> close() => _closing ??= _send(null).then<void>((_) {});
}

Future<void> _serve((SendPort, StorageConnection Function()) config) async {
  final (reply, connect) = config;
  final commands = ReceivePort();
  StorageConnection? db;
  try {
    db = connect();
    reply.send(commands.sendPort);
    await for (final command in commands) {
      if (command == null) {
        db.close();
        reply.send('');
        return;
      }
      final (op, payload) = command as (String, String);
      try {
        reply.send(db.request(op, payload));
      } catch (error) {
        reply.send(error);
      }
    }
  } catch (error) {
    reply.send(error);
  } finally {
    commands.close();
    db?.close();
  }
}
