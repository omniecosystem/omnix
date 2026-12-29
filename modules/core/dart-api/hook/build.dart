// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';
import 'package:crypto/crypto.dart';
import 'dart:convert';
import 'package:native_toolchain_rust/native_toolchain_rust.dart' as rust;
import 'package:hooks/hooks.dart';
import 'package:code_assets/code_assets.dart';

import '../tool/src/litertlm_bundle.dart';
import '../tool/src/runtime_selection.dart';
import '../tool/src/apple_litertlm_bundle.dart';
import '../tool/src/windows_crt.dart';
import '../tool/src/embedding_engine_bundle.dart';
import '../tool/src/target_support.dart';
import '../tool/src/android_litertlm_bundle.dart';
import '../tool/src/android_toolchain.dart';
import '../tool/src/prebuilt_bridge.dart';
import '../tool/src/native_asset.dart';

void main(List<String> args) async {
  await build(args, (input, output) async {
    if (!input.config.buildCodeAssets) return;
    final defines = coreTargetDefines({
      for (final key in [
        'runtimes',
        'llamacpp',
        'embeddings',
        'embedding_engine',
        'model_installation',
        'litertlm_constraint_assets',
        'litertlm_assets',
        'litertlm_backends',
        input.config.code.targetOS.name,
      ])
        if (input.userDefines[key] != null) key: input.userDefines[key],
    }, input.config.code.targetOS.name);
    final features = selectRuntimeFeatures({
      'runtimes': defines['runtimes'] ?? const ['litertlm'],
      if (defines['llamacpp'] != null) 'llamacpp': defines['llamacpp'],
    });
    final embeddings = defines['embeddings'];
    final installation = defines['model_installation'];
    if (installation != null && installation is! bool) {
      throw ArgumentError('omnix_core.model_installation must be a boolean.');
    }
    if (embeddings != null && embeddings is! bool) {
      throw ArgumentError('omnix_core.embeddings must be a boolean.');
    }
    validateCoreTarget(
      input.config.code.targetOS,
      input.config.code.targetArchitecture,
      features: features,
      legacyEmbeddings: embeddings == true,
    );
    if (input.config.code.targetOS == OS.android) {
      validateAndroidCoreApi(input.config.code.android.targetNdkApi);
    }
    if (installation == true) features.add('model-installation');
    if (embeddings == true) {
      if (!features.contains('litertlm')) {
        throw ArgumentError(
          'Embeddings currently require the litertlm runtime.',
        );
      }
      features.add('litertlm-embeddings');
    }
    final llamaCpp = features.contains('llamacpp');
    final embeddingEngine = defines['embedding_engine'];
    if (embeddingEngine != null && embeddingEngine is! bool) {
      throw ArgumentError('omnix_core.embedding_engine must be a boolean.');
    }
    final os = input.config.code.targetOS;
    if (os == OS.macOS || os == OS.iOS) {
      if (embeddingEngine == true ||
          installation == true ||
          defines['litertlm_backends'] != null ||
          !includeLiteRtLmAssets(defines['litertlm_assets']) ||
          defines['litertlm_constraint_assets'] == 'external') {
        throw UnsupportedError(
          'Apple qualification covers bundled CPU text chat only.',
        );
      }
      if (!await bundlePrebuiltBridge(input, output, features)) {
        throw UnsupportedError('Apple requires a staged ARM64 Core bridge.');
      }
      await bundleAppleRuntime(input, output);
      return;
    }
    if (embeddingEngine == true) {
      if (!features.contains('litertlm')) {
        throw ArgumentError('Embedding engine requires the litertlm runtime.');
      }
      features.add('litertlm-embedding-engine');
      if (input.config.code.targetOS == OS.windows) {
        final libraries = await prepareEmbeddingEngineBundle(
          input.outputDirectory,
          sourceArchive: input.userDefines['embedding_engine_archive'] == null
              ? null
              : File(input.userDefines['embedding_engine_archive'] as String),
        );
        for (final library in libraries) {
          output.assets.code.add(
            CodeAsset(
              package: input.packageName,
              name: 'runtime/${library.name}',
              file: library.file,
              linkMode: DynamicLoadingBundled(),
            ),
          );
        }
      }
    }
    final bundleLiteRtLm = includeLiteRtLmAssets(defines['litertlm_assets']);
    if (bundleLiteRtLm &&
        features.contains('litertlm') &&
        input.config.code.targetOS == OS.android) {
      final archive = configuredPath(input, 'litertlm_android_archive');
      final selected = archive == null
          ? await _androidCpuAsset(input, output, defines['litertlm_backends'])
          : File.fromUri(archive);
      output.dependencies.add(selected.uri);
      final libraries = await prepareAndroidLiteRtLmBundle(
        input.outputDirectory,
        sourceArchive: selected,
        backends: defines['litertlm_backends'],
        includeConstraintProvider: includeAndroidConstraintProvider(
          defines['litertlm_constraint_assets'],
        ),
      );
      for (final library in libraries) {
        output.assets.code.add(
          CodeAsset(
            package: input.packageName,
            name: library.name,
            file: library.file,
            linkMode: DynamicLoadingBundled(),
          ),
        );
      }
    }
    if (bundleLiteRtLm &&
        features.contains('litertlm') &&
        input.config.code.targetOS == OS.windows &&
        input.config.code.targetArchitecture == Architecture.x64) {
      final local = configuredPath(input, 'litertlm_archive');
      if (local != null) output.dependencies.add(local);
      final libraries = await prepareLiteRtLmBundle(
        input.outputDirectory,
        backends: defines['litertlm_backends'],
        sourceArchive: local == null ? null : File.fromUri(local),
        offline: nativeOffline(input),
      );
      for (final library in libraries) {
        output.assets.code.add(
          CodeAsset(
            package: input.packageName,
            name: 'runtime/${library.name}',
            file: library.file,
            linkMode: DynamicLoadingBundled(),
          ),
        );
      }
    }
    if (await bundlePrebuiltBridge(input, output, features)) return;
    // Only a source checkout or a staged source distribution has this crate.
    final cratePath =
        await File.fromUri(
          input.packageRoot.resolve('rust/Cargo.toml'),
        ).exists()
        ? 'rust'
        : '../c-api';
    if (!await File.fromUri(
      input.packageRoot.resolve('$cratePath/Cargo.toml'),
    ).exists()) {
      throw UnsupportedError(
        'No matching compiled Core profile or C adapter sources.',
      );
    }
    final environment = <String, String>{
      ...androidToolchainEnvironment(input.config.code),
      if (input.config.code.targetOS == OS.windows)
        ...staticWindowsCrt(Platform.environment),
      if (features.contains('litertlm'))
        'OMNIX_CORE_LITERTLM_HOST_PACKAGING': '1',
      if (llamaCpp && input.config.code.targetOS == OS.windows)
        'CMAKE_GENERATOR_x86_64_pc_windows_msvc': 'NMake Makefiles',
    };
    if (embeddings == true &&
        Platform.isWindows &&
        input.config.code.targetOS == OS.windows) {
      // SentencePiece's protobuf object names need a shorter root than the
      // default temporary build directory. Preserve the hook
      // configuration discriminator and use the same official Rust builder.
      final key = sha256
          .convert(utf8.encode(input.outputDirectoryShared.toString()))
          .toString()
          .substring(0, 12);
      final profile = Platform.environment['USERPROFILE'];
      if (profile == null || profile.isEmpty) {
        throw StateError('Windows native embedding build needs USERPROFILE.');
      }
      final cache = Directory.fromUri(
        Directory(profile).uri.resolve('.omnix/c/$key/'),
      );
      await cache.create(recursive: true);
      await rust.RustBuilder(
        assetName: 'src/ffi/core.g.dart',
        cratePath: cratePath,
        enableDefaultFeatures: false,
        features: features,
        extraCargoEnvironmentVariables: environment,
      ).run(
        input: BuildInput({...input.json, 'out_dir_shared': cache.path}),
        output: output,
      );
      return;
    }
    await rust.RustBuilder(
      assetName: 'src/ffi/core.g.dart',
      cratePath: cratePath,
      enableDefaultFeatures: false,
      features: features,
      extraCargoEnvironmentVariables: environment,
    ).run(input: input, output: output);
  });
}

Future<File> _androidCpuAsset(
  BuildInput input,
  BuildOutputBuilder output,
  Object? backends,
) async {
  final libs = androidLiteRtLmBundleLibraries(backends);
  final index = File.fromUri(input.packageRoot.resolve('native/manifest.json'));
  if (libs != androidLiteRtLmLibraries) {
    throw StateError(
      'Set omnix_core.litertlm_android_archive to a pinned GPU archive.',
    );
  }
  if (await index.exists()) {
    output.dependencies.add(index.uri);
    final manifest =
        jsonDecode(await index.readAsString()) as Map<String, dynamic>;
    validateCoreManifest(manifest, package: input.packageName);
    if (manifest.containsKey('android_cpu')) {
      if (manifest['android_cpu'] != androidLiteRtLmPrefillSha256) {
        throw const FormatException('Unknown Android CPU runtime pin.');
      }
      const name = 'litertlm-android-arm64-cpu.tar.gz';
      return acquireAsset(
        url: releaseAsset(
          input.packageName,
          manifest['version'] as String,
          name,
        ),
        digest: androidLiteRtLmPrefillSha256,
        name: name,
        mirror: nativeMirror(input),
        offline: nativeOffline(input),
      );
    }
  }
  return fetchAndroidCpuRuntime(
    mirror: nativeMirror(input),
    offline: nativeOffline(input),
  );
}
