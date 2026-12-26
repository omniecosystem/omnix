// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:omnix_core/omnix_core.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  testWidgets(
    'Core streams Gemma replies from the embedded runtime',
    (tester) async {
      await tester.runAsync(() async {
        final core = OmnixCore();
        expect(
          await core.supportedPlatforms(),
          contains(Platform.operatingSystem),
        );
        final executable = File(Platform.resolvedExecutable);
        final root = Platform.isMacOS
            ? executable.parent.parent
            : executable.parent;
        final assets = Platform.isMacOS
            ? 'Frameworks/App.framework/Resources/flutter_assets/'
            : 'Frameworks/App.framework/flutter_assets/';
        final file = File.fromUri(root.uri.resolve('${assets}gemma.litertlm'));
        expect(await file.length(), 2588147712);
        final temp = await Directory.systemTemp.createTemp('omnix-chat-');
        addTearDown(() => temp.delete(recursive: true));
        final model = await core.loadModel(
          modelPath: file.path,
          cacheDirectory: temp.path,
        );
        try {
          final chat = await model.startConversation(
            systemPrompt: 'Answer briefly and clearly.',
          );
          try {
            for (final (question, expected) in [
              (
                'What is the capital of France? Reply with the city name only.',
                'paris',
              ),
              (
                'Which country is that city in? Reply with the country name only.',
                'france',
              ),
            ]) {
              final answer = await chat.sendStream(question).join();
              expect(answer.toLowerCase(), contains(expected));
              print('Gemma replied: $answer');
            }
          } finally {
            await chat.close();
          }
        } finally {
          await model.close();
        }
      });
    },
    timeout: const Timeout(Duration(minutes: 5)),
  );
}
