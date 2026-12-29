// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';
import 'package:omnix_core/omnix_core.dart';
import 'package:omnix_core/src/ffi/core_transport.dart';
import 'package:test/test.dart';

void main() {
  const library = String.fromEnvironment('OMNIX_CORE_FFI_LIBRARY');
  final modelPath = Platform.environment['OMNIX_LITERT_MODEL'];
  test(
    'FFI streams, restores and stops an actual LiteRT-LM session',
    () async {
      final transport = await FfiCoreTransport.open(library);
      addTearDown(transport.close);
      final core = OmnixCore(transport: transport);
      final model = await core.loadModel(
        modelPath: modelPath!,
        libraryPath: Platform.environment['OMNIX_TEST_LITERT_LIBRARY'],
        shareRuntime: true,
        cacheDirectory: Platform.environment['OMNIX_TEST_CACHE'],
      );
      addTearDown(model.close);
      const sampling = OmnixCoreSamplingOptions(temperature: 0);
      final chat = await model.startConversation(sampling: sampling);
      addTearDown(chat.close);
      final text = await chat
          .sendStream('What is the capital of France? One word.')
          .join();
      expect(text.toLowerCase(), contains('paris'));
      final snapshot = await chat.exportHistory();
      expect(snapshot, isNotEmpty);
      await chat.close();
      final resumed = await model.startConversation(sampling: sampling);
      addTearDown(resumed.close);
      await resumed.restoreHistory(snapshot);
      expect(await resumed.exportHistory(), contains('Paris'));
      await resumed.setThinking(true);
      await resumed.setThinking(false);
      await resumed.reconfigure(maxOutputTokens: 512, sampling: sampling);
      await model.close();
      var chunks = 0;
      await for (final token in resumed.sendStream(
        'Count from 1 to 250, one number per line.',
      )) {
        if (token.isNotEmpty && ++chunks == 2) await resumed.cancelGeneration();
      }
      expect(chunks, greaterThanOrEqualTo(2));
      expect(chunks, lessThan(100));
      expect(
        (await resumed.send(
          'What is the capital of Italy? One word.',
        )).toLowerCase(),
        contains('rome'),
      );
      await resumed.close();
      expect(await core.sharedModelCount(), 0);
    },
    skip: library.isEmpty || modelPath == null,
    timeout: const Timeout(Duration(minutes: 4)),
  );
}
