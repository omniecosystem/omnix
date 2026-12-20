import 'dart:io';

import 'package:path/path.dart' as p;
import 'package:test/test.dart';

import '../tool/src/sqlite_build_cache.dart';

void main() {
  late Directory sandbox;
  late Directory target;
  const triple = 'aarch64-linux-android';

  Future<File> write(List<String> parts, [String content = 'fixture']) async {
    final file = File(p.joinAll([target.path, ...parts]));
    await file.parent.create(recursive: true);
    return file.writeAsString(content);
  }

  setUp(() async {
    sandbox = await Directory.systemTemp.createTemp('sqlite-cache-test-');
    target = await Directory(p.join(sandbox.path, 'target')).create();
  });
  tearDown(() => sandbox.delete(recursive: true));

  test('recognizes the exact missing binding in the current hook cache', () {
    final path = p.joinAll([
      sandbox.path,
      'frb_native_assets_1234abcd',
      'dbad43c563',
      'target',
      triple,
      'release',
      'build',
      'libsqlite3-sys-123a',
      'out',
      'bindgen.rs',
    ]);
    final diagnostic = "error: couldn't read `$path`: not found";
    final cache = sqliteTargetFromMissingBindings(
      diagnostic,
      temporaryDirectory: sandbox,
      configuration: 'dbad43c563',
    );
    expect(
      cache?.path,
      p.join(
        sandbox.path,
        'frb_native_assets_1234abcd',
        'dbad43c563',
        'target',
      ),
    );
    expect(
      sqliteTargetFromMissingBindings(
        diagnostic,
        temporaryDirectory: sandbox,
        configuration: 'another-config',
      ),
      isNull,
    );
  });

  test('ignores ordinary compiler errors and non-cache paths', () {
    for (final message in [
      'error: type mismatch',
      "error: couldn't read `${p.join(sandbox.parent.path, 'bindgen.rs')}`",
      "error: couldn't read `${p.join(sandbox.path, 'sources', 'bindgen.rs')}`",
    ]) {
      expect(
        sqliteTargetFromMissingBindings(
          message,
          temporaryDirectory: sandbox,
          configuration: 'dbad43c563',
        ),
        isNull,
      );
    }
  });

  test(
    'regenerates missing bindings and preserves unrelated artifacts',
    () async {
      await write([
        triple,
        'release',
        'build',
        'libsqlite3-sys-123a',
        'output',
      ]);
      final targetFingerprint = await write([
        triple,
        'release',
        '.fingerprint',
        'libsqlite3-sys-123a',
        'stamp',
      ]);
      final hostFingerprint = await write([
        'release',
        '.fingerprint',
        'libsqlite3-sys-456b',
        'stamp',
      ]);
      final unrelated = await write([
        triple,
        'release',
        '.fingerprint',
        'other-crate-123a',
        'stamp',
      ]);
      final archive = await write([
        triple,
        'release',
        'build',
        'libsqlite3-sys-123a',
        'out',
        'libsqlite3.a',
      ]);
      final database = await File(
        p.join(sandbox.path, 'user.sqlite'),
      ).writeAsString('user data');
      final messages = <String>[];
      final result = await withSqliteBuildCache(
        target: target,
        log: messages.add,
        build: () async {
          expect(await targetFingerprint.exists(), false);
          expect(await hostFingerprint.exists(), false);
          await write([
            triple,
            'release',
            'build',
            'libsqlite3-sys-123a',
            'out',
            'bindgen.rs',
          ]);
          return 42;
        },
      );
      expect(result, 42);
      expect(messages.single, contains('invalidated 2'));
      expect(await unrelated.exists(), true);
      expect(await archive.exists(), true);
      expect(await database.readAsString(), 'user data');
      messages.clear();
      await withSqliteBuildCache(
        target: target,
        log: messages.add,
        build: () async {},
      );
      expect(messages, isEmpty);
    },
  );

  test('healthy bindings keep all Cargo fingerprints', () async {
    await write([triple, 'release', 'build', 'libsqlite3-sys-123a', 'output']);
    await write([
      triple,
      'release',
      'build',
      'libsqlite3-sys-123a',
      'out',
      'bindgen.rs',
    ]);
    final fingerprint = await write([
      triple,
      'release',
      '.fingerprint',
      'libsqlite3-sys-123a',
      'stamp',
    ]);
    await withSqliteBuildCache(target: target, build: () async {});
    expect(await fingerprint.exists(), true);
  });

  test('an unfinished first build does not invalidate other work', () async {
    await write([
      triple,
      'release',
      'build',
      'libsqlite3-sys-123a',
      'invoked.timestamp',
    ]);
    final fingerprint = await write([
      'release',
      '.fingerprint',
      'libsqlite3-sys-123a',
      'stamp',
    ]);
    await withSqliteBuildCache(target: target, build: () async {});
    expect(await fingerprint.exists(), true);
  });

  test('ordinary compiler failures propagate without a retry loop', () async {
    var attempts = 0;
    await expectLater(
      withSqliteBuildCache<void>(
        target: target,
        build: () async {
          attempts++;
          throw StateError('compiler failure');
        },
      ),
      throwsStateError,
    );
    expect(attempts, 1);
    await withSqliteBuildCache(target: target, build: () async {});
  });

  test('rejects a non-target root before touching it', () async {
    await expectLater(
      withSqliteBuildCache(target: sandbox, build: () async {}),
      throwsArgumentError,
    );
    expect(await sandbox.exists(), true);
    expect(await sandbox.list().length, 1);
  });
}
