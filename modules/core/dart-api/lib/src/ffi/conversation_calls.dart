// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

part of 'model_registry.dart';

typedef _Event = Bool Function(Pointer<Void>, Uint32, Pointer<Uint8>, Size);

Pointer<OmnixSampling> _sampling(Arena arena, String? json) {
  if (json == null) return nullptr;
  final options = OmnixCoreSamplingOptions.fromJson(
    jsonDecode(json) as Map<String, dynamic>,
  );
  final result = arena<OmnixSampling>();
  result.ref
    ..temperature = options.temperature
    ..top_k = options.topK
    ..top_p = options.topP
    ..seed = options.seed;
  return result;
}

extension ConversationCalls on ModelRegistry {
  Pointer<OmnixConversation> _session(BigInt id) =>
      _sessions[id] ?? (throw StateError('Unknown conversation handle.'));

  String history(BigInt id, String? snapshot, bool? thinking) => using((arena) {
    final session = _session(id);
    final error = arena<Pointer<Char>>();
    if (snapshot != null) {
      _api.omnix_conversation_restore(
        session,
        _text(arena, snapshot),
        thinking == null ? -1 : (thinking ? 1 : 0),
        error,
      );
      checkError(_api, error);
    }
    final result = _api.omnix_conversation_export(session, error);
    checkError(_api, error);
    return takeString(_api, result);
  });

  void configure(BigInt id, int tokens, String? sampling) => using((arena) {
    if (tokens <= 0 || tokens > 0x7fffffff) {
      throw ArgumentError('Invalid output limit.');
    }
    final error = arena<Pointer<Char>>();
    _api.omnix_conversation_reconfigure(
      _session(id),
      tokens,
      _sampling(arena, sampling),
      error,
    );
    checkError(_api, error);
  });

  void setThinking(BigInt id, bool enabled) => using((arena) {
    final error = arena<Pointer<Char>>();
    _api.omnix_conversation_set_thinking(_session(id), enabled, error);
    checkError(_api, error);
  });

  void send(
    BigInt id,
    List<OmnixInputPart> input,
    int cancellation,
    void Function(OmnixCoreOutput) emit,
  ) => using((arena) {
    if (input.isEmpty) throw ArgumentError('Empty message.');
    final parts = arena<OmnixPart>(input.length);
    for (var i = 0; i < input.length; i++) {
      final part = input[i];
      final bytes = part.text == null ? part.bytes : utf8.encode(part.text!);
      if (bytes.isEmpty) throw ArgumentError('Empty input part.');
      final data = arena<Uint8>(bytes.length);
      data.asTypedList(bytes.length).setAll(0, bytes);
      parts[i]
        ..kind = part.kind.index
        ..data = data
        ..size = bytes.length;
    }
    final error = arena<Pointer<Char>>();
    Object? failure;
    // This entry point dispatches callbacks synchronously on the worker.
    // Copy the borrowed native bytes before the callback returns.
    final callback = NativeCallable<_Event>.isolateLocal((
      Pointer<Void> _,
      int kind,
      Pointer<Uint8> data,
      int size,
    ) {
      try {
        emit(
          OmnixCoreOutput(
            OmnixCoreOutputKind.values[kind],
            utf8.decode(data.asTypedList(size)),
          ),
        );
        return true;
      } catch (e) {
        failure = e;
        return false;
      }
    }, exceptionalReturn: false);
    try {
      final status = _api.omnix_conversation_send_events_on_caller(
        _session(id),
        parts,
        input.length,
        Pointer.fromAddress(cancellation),
        callback.nativeFunction,
        nullptr,
        error,
      );
      checkError(_api, error);
      if (failure != null) throw StateError('Invalid native event: $failure');
      if (status != 0 && status != 1) throw StateError('Generation failed.');
    } finally {
      callback.close();
    }
  });
}
