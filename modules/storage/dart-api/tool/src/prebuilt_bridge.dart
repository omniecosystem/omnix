// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:io';

import 'package:code_assets/code_assets.dart';
import 'package:flutter_rust_bridge_hooks/flutter_rust_bridge_hooks.dart';

import 'native_asset.dart';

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
  final target = bridgeTarget(
    os,
    code.targetArchitecture,
    sdk: os == OS.iOS ? code.iOS.targetSdk : null,
  );
  final profile = (features.toList()..sort()).join('+');
  final directory = input.packageRoot.resolve('native/');
  final file = await verifiedBridge(
    directory: directory,
    mirror: nativeMirror(input),
    offline: nativeOffline(input),
    mode: mode,
    target: target,
    profile: profile,
    package: input.packageName,
  );
  if (file == null) return false;
  output.dependencies.add(directory.resolve('manifest.json'));
  output.dependencies.add(file);
  // Keep the loader basename independent of the release asset filename.
  final staged = File.fromUri(
    input.outputDirectory.resolve(bridgeName(target, input.packageName)),
  );
  await staged.parent.create(recursive: true);
  await File.fromUri(file).copy(staged.path);
  output.assets.code.add(
    CodeAsset(
      package: input.packageName,
      name: 'src/rust/frb_generated.io.dart',
      file: staged.uri,
      linkMode: DynamicLoadingBundled(),
    ),
  );
  return true;
}

bool nativeOffline(BuildInput input) {
  final value = input.userDefines['offline'] ?? false;
  if (value is! bool) throw ArgumentError('offline must be a boolean.');
  return value;
}

Uri? configuredPath(BuildInput input, String key) {
  final value = input.userDefines[key];
  if (value == null) return null;
  if (value is! String || value.isEmpty) {
    throw ArgumentError('Expected a path for $key.');
  }
  return File(value).isAbsolute ? File(value).uri : input.userDefines.path(key);
}

Directory? nativeMirror(BuildInput input) {
  final uri = configuredPath(input, 'native_dir');
  return uri == null ? null : Directory.fromUri(uri);
}

// ARM64 devices and Apple Silicon simulators use different Mach-O platforms.
String bridgeTarget(OS os, Architecture architecture, {IOSSdk? sdk}) {
  if (os == OS.iOS) {
    if (sdk == IOSSdk.iPhoneSimulator) return 'ios-sim-${architecture.name}';
    if (sdk != IOSSdk.iPhoneOS) throw ArgumentError('Missing iOS SDK.');
    return 'ios-${architecture.name}';
  }
  return '${os.name}-${architecture.name}';
}

String bridgeName(String target, String package) => switch (target) {
  'windows-x64' => '${package}_bridge.dll',
  'android-arm64' => 'lib${package}_bridge.so',
  'macos-arm64' ||
  'ios-arm64' ||
  'ios-sim-arm64' => 'lib${package}_bridge.dylib',
  _ => throw UnsupportedError('Unsupported prebuilt target $target'),
};

Uri releaseAsset(String package, String version, String asset) {
  if (!RegExp(r'^[0-9]+\.[0-9]+\.[0-9]+$').hasMatch(version) ||
      !RegExp(r'^[a-zA-Z0-9_.-]+$').hasMatch(asset)) {
    throw const FormatException('Invalid native release metadata.');
  }
  final module = package.substring('omnix_'.length);
  return Uri.https(
    'github.com',
    '/omniecosystem/omnix/releases/download/dart-$module-v$version/$asset',
  );
}

/// Only missing profiles can fall back. An advertised but damaged binary is
/// a packaging error even in automatic mode.
Future<Uri?> verifiedBridge({
  required Uri directory,
  Directory? mirror,
  bool offline = false,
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
    if (manifest['package'] != package || manifest['schema'] != 2) {
      throw FormatException('Invalid $package bridge manifest.');
    }
    final hashes = manifest['sha256'] as Map<String, dynamic>;
    if (hashes.containsKey(key)) {
      final name = bridgeName(target, package);
      final asset = "$target-${profile.replaceAll('+', '-')}-$name";
      final file = await acquireAsset(
        url: releaseAsset(package, manifest['version'] as String, asset),
        digest: hashes[key] as String,
        name: name,
        mirror: mirror,
        offline: offline,
      );
      return file.uri;
    }
  }
  if (mode == 'prebuilt') {
    throw UnsupportedError('No prebuilt $package bridge for $key.');
  }
  return null;
}
