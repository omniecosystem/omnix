// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';
import 'package:omnix_core/omnix_core.dart';
import 'package:test/test.dart';

const spec = OmnixModelSpec(
  filename: 'probe.gguf',
  bytes: 8,
  role: 'chat',
  sha256: '527ee9a8eac07fc69af277c264ea5bf5c0f037c442b5c3336c18aa10d2096bd6',
);

void main() {
  const library = String.fromEnvironment('OMNIX_CORE_FFI_LIBRARY');
  group(
    'Installer via C ABI',
    () {
      late Directory temp;
      late File source;
      late OmnixModelInstaller store;
      setUp(() {
        temp = Directory.systemTemp.createTempSync('omnix-ffi-');
        store = OmnixModelInstaller(
          root: temp.uri.resolve('models').toFilePath(),
        );
        source = File.fromUri(temp.uri.resolve('source.bin'))
          ..writeAsBytesSync([71, 71, 85, 70, 3, 0, 0, 0]);
      });
      tearDown(() => temp.deleteSync(recursive: true));

      Future<OmnixModelInstallation> start() =>
          store.install(spec: spec, source: source.path, network: false);

      test('rejects a relative store before starting a worker', () async {
        await expectLater(
          OmnixModelInstaller(
            root: 'relative',
          ).install(spec: spec, source: source.path, network: false),
          throwsArgumentError,
        );
        await expectLater(
          store.completeTransfer('bad\x00id'),
          throwsArgumentError,
        );
      });

      test(
        'installs, verifies reuse and distinguishes adopted files',
        () async {
          final job = await start();
          final updates = await job.updates.toList();
          expect(updates.last.phase, 'installed', reason: updates.last.error);
          expect(updates.last.received, 8);
          expect(updates.where((u) => u.terminal), hasLength(1));
          await expectLater(job.updates.drain<void>(), throwsStateError);
          await job.cancel();
          final installed = (await store.installed()).single;
          expect(installed.path, updates.last.path);
          expect((await (await start()).updates.last).path, installed.path);
          expect(await store.remove(spec), isNull);
          expect(File(installed.path).existsSync(), isFalse);
          final adopted = await store.adoptFile(spec: spec, path: source.path);
          expect(await store.remove(spec), adopted.path);
          expect(source.existsSync(), isTrue);
        },
      );

      test(
        'recovers a partial transfer and returns the persisted record',
        () async {
          final pending = await store.reserveTransfer(spec);
          final reopened = OmnixModelInstaller(root: store.root);
          expect((await reopened.pendingTransfers()).single.id, pending.id);
          final staging = File(pending.path)..writeAsBytesSync([1]);
          await expectLater(
            reopened.completeTransfer(pending.id),
            throwsStateError,
          );
          expect(await reopened.installed(), isEmpty);
          staging.writeAsBytesSync(source.readAsBytesSync());
          final installed = await reopened.completeTransfer(pending.id);
          expect(installed.spec.toJson(), spec.toJson());
          expect(installed.path, (await reopened.installed()).single.path);
          expect(await reopened.pendingTransfers(), isEmpty);
        },
      );

      test('invalid digest fails without activation', () async {
        source.writeAsBytesSync(List.filled(8, 0));
        final update = await (await start()).updates.last;
        expect(update.phase, 'failed');
        expect(update.error, contains('verification'));
        expect(await store.installed(), isEmpty);
      });

      test(
        'cancels before the first chunk and drains subscription cleanup',
        () async {
          final job = await start();
          await job.cancel();
          expect((await job.updates.last).phase, 'cancelled');
          final next = await start();
          await next.updates.take(1).drain<void>();
          expect(await store.installed(), isEmpty);
        },
      );

      test(
        'cancels an active import after progress',
        () async {
          // Use a debug native build for this timing-dependent stress probe.
          const size = 128 * 1024 * 1024;
          source.openSync(mode: FileMode.append)
            ..truncateSync(size)
            ..closeSync();
          final job = await store.install(
            spec: OmnixModelSpec(
              filename: spec.filename,
              bytes: size,
              role: spec.role,
              sha256: spec.sha256,
            ),
            source: source.path,
            network: false,
          );
          var interrupted = false;
          await for (final update in job.updates) {
            if (update.phase == 'transferring' &&
                update.received > 0 &&
                update.received < size) {
              interrupted = true;
              await job.cancel();
            }
            if (update.terminal) {
              expect(update.phase, 'cancelled', reason: update.error);
            }
          }
          expect(interrupted, isTrue);
          expect(await store.installed(), isEmpty);
        },
        skip: !const bool.fromEnvironment('OMNIX_TEST_SLOW_IMPORT'),
      );

      test(
        'verifies a pinned GGUF vocabulary over HTTPS',
        () async {
          const vocab = OmnixModelSpec(
            filename: 'vocab.gguf',
            bytes: 627549,
            role: 'embedding',
            sha256:
                'fbcbe22278fb302694d5f4a41bfe48c5f90e8e3554eab1c0435387dff654a854',
          );
          final job = await store.install(
            spec: vocab,
            source:
                'https://raw.githubusercontent.com/ggml-org/llama.cpp/df263f8d224348370e1c5cd0cab7cd04c863f953/models/ggml-vocab-bert-bge.gguf',
          );
          final result = await job.updates.last;
          expect(result.phase, 'installed', reason: result.error);
          expect(File(result.path!).lengthSync(), vocab.bytes);
        },
        skip: !const bool.fromEnvironment('OMNIX_TEST_NETWORK'),
      );
    },
    skip: library.isEmpty ? 'Requires local direct FFI build.' : false,
  );
}
