import 'dart:io';

import 'package:omnix/omnix.dart';
import 'package:test/test.dart';

void main() {
  final bridge = Platform.environment['OMNIX_SESSION_TEST_BRIDGE'];
  final runtime = Platform.environment['OMNIX_SESSION_TEST_RUNTIME'];
  final model = Platform.environment['OMNIX_SESSION_TEST_MODEL'];
  final enabled =
      Platform.environment['OMNIX_CONTEXT_COMPACTION_TEST'] == 'true';

  test(
    'native text compaction is opt-in and continues beyond the input limit',
    () async {
      await initializeOmnixSessionLibrary(bridge!);
      final engine = await OmnixCognitiveEngine.open(
        runtimes: ['litertlm'],
        libraryPath: runtime!,
        contextTokens: 2048,
      );
      OmnixInteractionSession? session;
      final filler = List.generate(180, (index) => 'item$index').join(' ');
      try {
        session = await engine.startSession(
          modelPath: model!,
          instructions: 'For each message reply only OK.',
          maxOutputTokens: 32,
        );
        // Default behavior must report an actual native limit, not summarize.
        Object? failure;
        for (var turn = 0; turn < 24 && failure == null; turn++) {
          try {
            await session.sendStream('Record $turn: $filler').drain<void>();
          } catch (error) {
            failure = error;
          }
        }
        expect(failure, isNotNull);
        expect(failure.toString(), contains('Input token ids are too long'));
        await session.close();
        session = await engine.startSession(
          modelPath: model,
          instructions: 'For each message reply only OK.',
          maxOutputTokens: 32,
        );
        await session.configureCompaction(enabled: true);
        for (var turn = 0; turn < 24; turn++) {
          final reply =
              (await session.sendStream('Record $turn: $filler').toList())
                  .join();
          expect(reply.trim(), isNotEmpty);
        }
        expect(
          await session.exportHistory(),
          contains('summarizes earlier conversation context'),
        );
        await session.configureCompaction(enabled: false);
      } finally {
        await session?.close();
        await engine.close();
      }
    },
    skip: !enabled || bridge == null || runtime == null || model == null
        ? 'Opt in with trusted bridge/runtime/model paths and OMNIX_CONTEXT_COMPACTION_TEST=true.'
        : false,
    timeout: const Timeout(Duration(minutes: 20)),
  );
}
