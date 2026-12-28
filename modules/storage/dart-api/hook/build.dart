// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:io';

import 'package:code_assets/code_assets.dart';
import 'package:hooks/hooks.dart';

import '../tool/src/bridge_target.dart';
import '../tool/src/component_selection.dart';
import '../tool/src/native_asset.dart';

void main(List<String> args) => build(args, (input, output) async {
  if (!input.config.buildCodeAssets) return;
  final bridge = input.userDefines['bridge'];
  if (bridge != null && bridge != 'auto' && bridge != 'prebuilt') {
    throw ArgumentError(
      'Storage uses prebuilt C libraries. Remove bridge: $bridge.',
    );
  }
  final code = input.config.code;
  final target = bridgeTarget(
    code.targetOS,
    code.targetArchitecture,
    sdk: code.targetOS == OS.iOS ? code.iOS.targetSdk : null,
  );
  final sqliteName = switch (target) {
    'windows-x64' => 'omnix_storage_c.dll',
    'linux-x64' => 'libomnix_storage_c.so',
    'android-arm64' when code.android.targetNdkApi >= 31 =>
      'libomnix_storage_c.so',
    'macos-arm64' ||
    'ios-arm64' ||
    'ios-sim-arm64' => 'libomnix_storage_c.dylib',
    _ => throw UnsupportedError(
      'Unsupported Storage target $target. Android ARM64 requires API 31+.',
    ),
  };
  final release = input.packageRoot.resolve('native/manifest.json');
  final local = !await File.fromUri(release).exists();
  final index = local
      ? input.packageRoot.resolve('.dart_tool/omnix/manifest.json')
      : release;
  if (!await File.fromUri(index).exists()) {
    throw StateError(
      'Storage assets missing. See contributor setup in README.md.',
    );
  }
  final manifest =
      jsonDecode(await File.fromUri(index).readAsString())
          as Map<String, dynamic>;
  if (manifest['schema'] != 1) {
    throw const FormatException('Invalid C asset manifest');
  }
  // The C library supplies both SQLite adapters in a single binary.
  final features = selectStorageFeatures({
    'engines': input.userDefines['engines'] ?? const ['sqlite'],
    'adapters': input.userDefines['adapters'],
  });
  final engines = features.where((e) => e == 'sqlite' || e == 'qdrant');
  final base = manifest['asset_base'] as String?;
  final offline = input.userDefines['offline'] ?? false;
  if (offline is! bool) throw ArgumentError('offline must be a boolean.');
  Directory? configuredDirectory(String key) {
    final value = input.userDefines[key];
    if (value == null) return null;
    if (value is! String || value.isEmpty) throw ArgumentError('Invalid $key');
    return Directory(value).isAbsolute
        ? Directory(value)
        : Directory.fromUri(
            input.userDefines.path(key) ??
                (throw ArgumentError('Cannot resolve $key')),
          );
  }

  output.dependencies.add(index);
  for (final engine in engines) {
    final hash = manifest['sha256']['$target/$engine-c'] as String?;
    if (hash == null) {
      throw UnsupportedError('No staged $engine library for $target.');
    }
    final name = engine == 'sqlite'
        ? sqliteName
        : sqliteName.replaceFirst('storage_c', 'vector_c');
    final asset = '$target-$engine-c-$name';
    final source = await acquireAsset(
      url: base == null ? Uri(path: asset) : Uri.parse('$base/$asset'),
      offline: offline || base == null,
      mirror:
          configuredDirectory('native_dir') ??
          (local ? Directory.fromUri(index.resolve('assets/')) : null),
      cache: configuredDirectory('native_cache'),
      name: name,
      digest: hash,
    );
    final staged = await source.copy(
      File.fromUri(input.outputDirectory.resolve(name)).path,
    );
    await verifyAsset(staged, hash);
    output.dependencies.add(source.uri);
    output.assets.code.add(
      CodeAsset(
        package: input.packageName,
        name: engine == 'sqlite' ? 'src/sqlite.g.dart' : 'src/vector.g.dart',
        file: staged.uri,
        linkMode: DynamicLoadingBundled(),
      ),
    );
  }
});
