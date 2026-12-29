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
  Future<Uri?> resolve(
    String mode, {
    String profile = 'litertlm',
    bool cAssets = false,
  }) => verifiedBridge(
    directory: root.uri,
    mirror: root,
    mode: mode,
    cAssets: cAssets,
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

  test('Core library names stay independent of binding language', () {
    for (final entry in const {
      'windows-x64': 'omnix_core.dll',
      'android-arm64': 'libomnix_core.so',
      'macos-arm64': 'libomnix_core.dylib',
      'ios-arm64': 'libomnix_core.dylib',
      'ios-sim-arm64': 'libomnix_core.dylib',
    }.entries) {
      expect(bridgeName(entry.key, 'omnix_core', cAssets: true), entry.value);
    }
  });

  test('C assets require their own manifest, filename and digest', () async {
    Future<Uri?> load() => resolve('auto', cAssets: true);
    await expectLater(load(), throwsFormatException);
    final index = File.fromUri(root.uri.resolve('manifest.json'));
    final data = jsonDecode(await index.readAsString()) as Map;
    data['schema'] = 3;
    await index.writeAsString(jsonEncode(data));
    await expectLater(resolve('auto'), throwsFormatException);
    await expectLater(load(), throwsA(isA<FileSystemException>()));
    final asset = await dll.rename(
      root.uri.resolve('windows-x64-litertlm-omnix_core.dll').toFilePath(),
    );
    expect(await load(), asset.uri);
    await expectLater(resolve('source', cAssets: true), throwsUnsupportedError);
    await expectLater(
      resolve('auto', profile: 'llamacpp', cAssets: true),
      throwsUnsupportedError,
    );
    await asset.writeAsString('changed');
    await expectLater(load(), throwsStateError);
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
