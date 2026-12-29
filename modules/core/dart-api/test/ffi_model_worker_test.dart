// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';

import 'package:omnix_core/src/ffi/model_worker.dart';
import 'package:test/test.dart';

void main() {
  const library = String.fromEnvironment('OMNIX_CORE_FFI_LIBRARY');
  for (final (key, provider) in [
    ('OMNIX_GGUF_MODEL', 'llamacpp-cpu'),
    ('OMNIX_LITERT_MODEL', 'litertlm-cpu'),
  ]) {
    final path = Platform.environment[key];
    test(
      '$provider shares only opted-in loads and retains live sessions',
      () async {
        final worker = await ModelWorker.spawn(library);
        addTearDown(worker.close);
        final options = (
          path: path!,
          library: null as String?,
          cache: key == 'OMNIX_LITERT_MODEL'
              ? Platform.environment['OMNIX_TEST_CACHE']
              : null,
          context: 2048,
          images: false,
          audio: false,
          shared: true,
        );
        expect(await worker.count(), 0);
        final handles = await Future.wait([
          worker.open(options),
          worker.open(options),
        ]);
        expect(handles.first.$2, provider);
        expect(handles.last.$2, provider);
        final first = handles.first.$1;
        final second = handles.last.$1;
        expect(first, isNot(second));
        expect(await worker.count(), 1);
        await worker.closeModel(first);
        await expectLater(worker.start(first, null, 128), throwsStateError);
        await expectLater(
          worker.start(second, 'a\x00b', 128),
          throwsArgumentError,
        );
        final session = await worker.start(second, null, 128);
        await worker.closeModel(second);
        expect(await worker.count(), 1);
        await worker.closeConversation(session);
        expect(await worker.count(), 0);
        final independent = await worker.open((
          path: path,
          library: null as String?,
          cache: options.cache,
          context: 2048,
          images: false,
          audio: false,
          shared: false,
        ));
        expect(independent.$2, provider);
        expect(await worker.count(), 0);
        final closing = worker.close();
        await expectLater(worker.count(), throwsStateError);
        await closing;
      },
      skip: library.isEmpty || path == null,
      timeout: const Timeout(Duration(minutes: 3)),
    );
  }
}
