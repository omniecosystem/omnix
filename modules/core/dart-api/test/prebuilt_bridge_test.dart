// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:test/test.dart';

import '../tool/src/prebuilt_bridge.dart';

void main() {
  late Directory root;
  late File dll;
  Future<Uri?> resolve(String mode, {String profile = 'litertlm'}) =>
      verifiedBridge(
        directory: root.uri,
        mirror: root,
        mode: mode,
        target: 'windows-x64',
        profile: profile,
        package: 'omnix_core',
      );

  setUp(() async {
    root = await Directory.systemTemp.createTemp('omnix_bridge_');
    addTearDown(() => root.delete(recursive: true));
    dll = File.fromUri(
      root.uri.resolve('windows-x64-litertlm-omnix_core_bridge.dll'),
    );
    await dll.create(recursive: true);
    await dll.writeAsString('sample');
    await File.fromUri(root.uri.resolve('manifest.json')).writeAsString(
      jsonEncode({
        'schema': 2,
        'version': '0.1.0',
        'package': 'omnix_core',
        'sha256': {
          'windows-x64/litertlm': sha256
              .convert(utf8.encode('sample'))
              .toString(),
        },
      }),
    );
  });

  test('matches only an exact profile', () async {
    expect(await resolve('auto'), dll.uri);
    expect(await resolve('prebuilt'), dll.uri);
    expect(await resolve('source'), isNull);
    expect(await resolve('auto', profile: 'llamacpp'), isNull);
    await expectLater(
      resolve('prebuilt', profile: 'llamacpp'),
      throwsUnsupportedError,
    );
    await expectLater(resolve('typo'), throwsArgumentError);
  });

  test(
    'never silently substitutes source for a damaged distribution',
    () async {
      await dll.writeAsString('changed');
      await expectLater(resolve('auto'), throwsStateError);
      await dll.delete();
      await expectLater(resolve('auto'), throwsA(isA<FileSystemException>()));
    },
  );

  test('source checkout works without a manifest', () async {
    await File.fromUri(root.uri.resolve('manifest.json')).delete();
    expect(await resolve('auto'), isNull);
    await expectLater(resolve('prebuilt'), throwsUnsupportedError);
  });
}
