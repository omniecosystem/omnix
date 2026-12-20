// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:io';

import 'package:code_assets/code_assets.dart';
import 'package:crypto/crypto.dart';
import 'package:flutter_rust_bridge_hooks/flutter_rust_bridge_hooks.dart';

/// A distribution may contain a subset of the possible bridge builds.
/// Source checkouts retain the normal Rust builder.
Future<bool> bundlePrebuiltBridge(
  BuildInput input,
  BuildOutputBuilder output,
  List<String> features,
) async {
  final code = input.config.code;
  final mode = input.userDefines['bridge'] ?? 'auto';
  final os = code.targetOS;
  // The ARM64 release binaries are linked against API 31. A source build
  // can still target older devices where the selected module permits it.
  if (os == OS.android && code.android.targetNdkApi < 31) {
    if (mode == 'prebuilt') {
      throw UnsupportedError('Prebuilt Android bridges require API 31+.');
    }
    if (mode == 'auto' || mode == 'source') return false;
  }
  final target = '${os.name}-${code.targetArchitecture.name}';
  final profile = (features.toList()..sort()).join('+');
  final directory = input.packageRoot.resolve('native/');
  final file = await verifiedBridge(
    directory: directory,
    mode: mode,
    target: target,
    profile: profile,
    package: input.packageName,
  );
  if (file == null) return false;
  output.dependencies.add(directory.resolve('manifest.json'));
  output.dependencies.add(file);
  output.assets.code.add(
    CodeAsset(
      package: input.packageName,
      name: 'src/rust/frb_generated.io.dart',
      file: file,
      linkMode: DynamicLoadingBundled(),
    ),
  );
  return true;
}

/// Only missing profiles can fall back. An advertised but damaged binary is
/// a packaging error even in automatic mode.
Future<Uri?> verifiedBridge({
  required Uri directory,
  required Object mode,
  required String target,
  required String profile,
  required String package,
}) async {
  if (!const {'auto', 'source', 'prebuilt'}.contains(mode)) {
    throw ArgumentError(
      'Expected $package.bridge to be auto, source or prebuilt.',
    );
  }
  if (mode == 'source') return null;
  final index = File.fromUri(directory.resolve('manifest.json'));
  final key = '$target/$profile';
  if (await index.exists()) {
    final manifest =
        jsonDecode(await index.readAsString()) as Map<String, dynamic>;
    if (manifest['package'] != package || manifest['schema'] != 1) {
      throw FormatException('Invalid $package bridge manifest.');
    }
    final hashes = manifest['sha256'] as Map<String, dynamic>;
    if (hashes.containsKey(key)) {
      final name = switch (target) {
        'windows-x64' => '${package}_bridge.dll',
        'android-arm64' => 'lib${package}_bridge.so',
        _ => throw UnsupportedError('Unsupported prebuilt target $target'),
      };
      final file = File.fromUri(directory.resolve('$key/$name'));
      final digest = await sha256.bind(file.openRead()).first;
      if (digest.toString() != hashes[key]) {
        throw StateError('Checksum mismatch for $package $key.');
      }
      return file.uri;
    }
  }
  if (mode == 'prebuilt') {
    throw UnsupportedError('No prebuilt $package bridge for $key.');
  }
  return null;
}
