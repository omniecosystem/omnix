// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';

import 'package:archive/archive.dart';
import 'package:code_assets/code_assets.dart';
import 'package:flutter_rust_bridge_hooks/flutter_rust_bridge_hooks.dart';

import 'native_asset.dart';
import 'prebuilt_bridge.dart';

const _digests = {
  'macos-arm64':
      'f95b27723324217f41a5b0b7aa04a24755e237f75b64ed37d852da8c249bfb67',
  'ios-arm64':
      '5d673601ef4691da74adee13e09230969399f41f7983aab9e305014663faaed1',
  'ios-sim-arm64':
      '739ca01a86b369b6542dba29c7003d6a51374c356032cce8aa2633001365e3f5',
};

Future<File> acquireAppleRuntime(
  String target, {
  Directory? mirror,
  bool offline = false,
}) {
  final digest = _digests[target];
  if (digest == null) throw UnsupportedError('Unknown Apple runtime $target');
  final name = 'litertlm-${target.replaceAll('-', '_')}.tar.gz';
  return acquireAsset(
    url: Uri.parse(
      'https://github.com/DenisovAV/flutter_edge_ai/releases/download/native-v0.18.0-h/$name',
    ),
    digest: digest,
    name: name,
    mirror: mirror,
    offline: offline,
  );
}

Future<List<File>> extractAppleRuntime(File archive, Uri output) async {
  final tar = TarDecoder().decodeBytes(
    GZipDecoder().decodeBytes(await archive.readAsBytes()),
  );
  final files = <File>[];
  for (final name in [
    'libLiteRtLm.dylib',
    'libGemmaModelConstraintProvider.dylib',
  ]) {
    final entry = tar.files.singleWhere(
      (e) => e.name == './$name' || e.name == name,
    );
    if (!entry.isFile || entry.isSymbolicLink || entry.content.isEmpty) {
      throw FormatException('Invalid Apple runtime library $name');
    }
    files.add(
      await File.fromUri(output.resolve(name)).writeAsBytes(entry.content),
    );
  }
  return files;
}

Future<void> bundleAppleRuntime(
  BuildInput input,
  BuildOutputBuilder output,
) async {
  final code = input.config.code;
  final target = bridgeTarget(
    code.targetOS,
    code.targetArchitecture,
    sdk: code.targetOS == OS.iOS ? code.iOS.targetSdk : null,
  );
  final archive = await acquireAppleRuntime(
    target,
    mirror: nativeMirror(input),
    offline: nativeOffline(input),
  );
  output.dependencies.add(archive.uri);
  for (final library in await extractAppleRuntime(
    archive,
    input.outputDirectory,
  )) {
    output.assets.code.add(
      CodeAsset(
        package: input.packageName,
        name: 'runtime/${library.uri.pathSegments.last}',
        file: library.uri,
        linkMode: DynamicLoadingBundled(),
      ),
    );
  }
}
