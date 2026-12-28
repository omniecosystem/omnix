// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:ffi';
import 'dart:io';

import 'package:core_abi_probe/src/core.g.dart';
import 'package:ffi/ffi.dart';

void main(List<String> args) => using((arena) {
  final core = Core(DynamicLibrary.open(args.single));
  final error = arena<Pointer<Char>>();
  Pointer<Char> text(String s) => s.toNativeUtf8(allocator: arena).cast();
  String take(Pointer<Char> value) {
    if (value == nullptr) throw StateError('Missing ABI result');
    try {
      return value.cast<Utf8>().toDartString();
    } finally {
      core.omnix_string_free(value);
    }
  }

  final dir = Directory.systemTemp.createTempSync('omnix-install-');
  try {
    final root = text(dir.uri.resolve('store').toFilePath());
    final source = File.fromUri(dir.uri.resolve('source.bin'))
      ..writeAsBytesSync([71, 71, 85, 70, 3, 0, 0, 0]);
    const hash =
        '527ee9a8eac07fc69af277c264ea5bf5c0f037c442b5c3336c18aa10d2096bd6';
    Pointer<Char> spec(String digest) => text(
      jsonEncode({
        'filename': 'probe.gguf',
        'bytes': 8,
        'role': 'chat',
        'sha256': digest,
      }),
    );
    final phases = <int>[];
    List records() =>
        jsonDecode(take(core.omnix_list_models(root, error))) as List;
    String install({
      bool stop = false,
      bool insecure = false,
      bool corrupt = false,
    }) {
      final cancel = core.omnix_cancellation_new();
      phases.clear();
      final callback =
          NativeCallable<
            Void Function(Pointer<Void>, Uint32, Uint64, Uint64)
          >.isolateLocal((Pointer<Void> _, int phase, int received, int total) {
            phases.add(received == 8 && total == 8 ? phase : -1);
            if (stop) core.omnix_cancel(cancel);
          });
      try {
        final result = core.omnix_install_model(
          root,
          spec(corrupt ? '0' * 64 : hash),
          text(insecure ? 'http://example.invalid/model' : source.path),
          insecure,
          nullptr,
          cancel,
          callback.nativeFunction,
          nullptr,
          error,
        );
        if (result == nullptr) {
          final message = take(error.value);
          error.value = nullptr;
          if (stop && message.contains('cancelled') ||
              insecure && message.contains('HTTPS') ||
              corrupt && message.contains('verification'))
            return '';
          throw StateError(message);
        }
        return take(result);
      } finally {
        callback.close();
        core.omnix_cancellation_free(cancel);
      }
    }

    for (final attempt in [
      install(stop: true),
      install(insecure: true),
      install(corrupt: true),
    ]) {
      if (attempt.isNotEmpty || records().isNotEmpty)
        throw StateError('Unexpected activation');
    }
    final path = install();
    if (phases.join(',') != '0,1' ||
        records().single['path'] != path ||
        install() != path ||
        phases.isNotEmpty)
      throw StateError('Install or reuse failed');
    final removed = take(core.omnix_remove_model(root, spec(hash), error));
    if (removed != 'null' ||
        File(path).existsSync() ||
        !source.existsSync() ||
        records().isNotEmpty)
      throw StateError('Incorrect removal');
    print(
      'Verified import, progress, reuse, list, removal, cancellation, HTTPS and digest checks.',
    );
  } finally {
    dir.deleteSync(recursive: true);
  }
});
