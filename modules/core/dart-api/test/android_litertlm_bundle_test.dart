// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';
import 'package:test/test.dart';
import '../tool/src/android_litertlm_bundle.dart';
import '../tool/src/runtime_selection.dart';

void main() {
  test('OpenCL profile excludes every WebGPU fallback component', () {
    expect(
      androidLiteRtLmBundleLibraries(['cpu', 'gpu'], openClOnly: true),
      androidLiteRtLmOpenClLibraries,
    );
    expect(androidLiteRtLmOpenClLibraries, hasLength(4));
    expect(
      androidLiteRtLmOpenClLibraries.any(
        (name) =>
            name.contains('WebGpu') ||
            name.contains('dawn') ||
            name == 'libLiteRtGpuAccelerator.so',
      ),
      isFalse,
    );
    expect(
      androidLiteRtLmBundleLibraries(['cpu'], openClOnly: true),
      androidLiteRtLmLibraries,
    );
  });
  test('Android acceleration packaging is explicit and symmetric', () {
    expect(androidLiteRtLmBundleLibraries(null), androidLiteRtLmLibraries);
    expect(androidLiteRtLmBundleLibraries(['cpu']), androidLiteRtLmLibraries);
    expect(
      androidLiteRtLmBundleLibraries(['gpu']),
      androidLiteRtLmGpuLibraries,
    );
    expect(
      androidLiteRtLmBundleLibraries(['cpu', 'gpu']),
      androidLiteRtLmGpuLibraries,
    );
    for (final invalid in [
      [],
      ['cpu', 'cpu'],
      ['unknown'],
      'gpu',
    ]) {
      expect(
        () => androidLiteRtLmBundleLibraries(invalid),
        throwsArgumentError,
      );
    }
    expect(
      () => androidLiteRtLmBundleLibraries(['npu']),
      throwsUnsupportedError,
    );
  });

  test(
    'offline CPU mirror rejects an altered archive without fallback',
    () async {
      final mirror = await Directory.systemTemp.createTemp('omnix-cpu-mirror-');
      addTearDown(() => mirror.delete(recursive: true));
      await File.fromUri(
        mirror.uri.resolve(androidCpuArchive),
      ).writeAsBytes([1]);
      await expectLater(
        fetchAndroidCpuRuntime(mirror: mirror, offline: true),
        throwsStateError,
      );
    },
  );

  final gpuArchive = Platform.environment['OMNIX_TEST_ANDROID_GPU_ARCHIVE'];
  final interactiveArchive =
      Platform.environment['OMNIX_TEST_ANDROID_INTERACTIVE_ARCHIVE'];
  test(
    'interactive archive extracts the OpenCL-only allowlist',
    () async {
      final directory = await Directory.systemTemp.createTemp('omnix-opencl-');
      addTearDown(() => directory.delete(recursive: true));
      final libraries = await prepareAndroidLiteRtLmBundle(
        directory.uri,
        sourceArchive: File(interactiveArchive!),
        backends: ['cpu', 'gpu'],
      );
      expect(
        libraries.map((entry) => entry.name),
        androidLiteRtLmOpenClLibraries,
      );
      expect(
        directory.listSync(recursive: true).whereType<File>(),
        hasLength(4),
      );
    },
    skip: interactiveArchive == null,
  );
  test(
    'verified GPU archive contains all eight native libraries',
    () async {
      final directory = await Directory.systemTemp.createTemp(
        'omnix-android-gpu-',
      );
      addTearDown(() => directory.delete(recursive: true));
      final libraries = await prepareAndroidLiteRtLmBundle(
        directory.uri,
        sourceArchive: File(gpuArchive!),
        backends: ['cpu', 'gpu'],
      );
      expect(
        libraries.map((library) => library.name),
        androidLiteRtLmGpuLibraries,
      );
      for (final library in libraries) {
        expect((await File.fromUri(library.file).readAsBytes()).take(4), [
          0x7f,
          0x45,
          0x4c,
          0x46,
        ]);
      }
    },
    skip: gpuArchive == null,
  );

  test(
    'public ARM64 runtime resolves online and from the verified offline cache',
    () async {
      final online = await fetchAndroidCpuRuntime();
      final cached = await fetchAndroidCpuRuntime(offline: true);
      expect(cached.path, online.path);
      final directory = await Directory.systemTemp.createTemp('omnix-cpu-');
      addTearDown(() => directory.delete(recursive: true));
      final libraries = await prepareAndroidLiteRtLmBundle(
        directory.uri,
        sourceArchive: cached,
      );
      expect(libraries.map((lib) => lib.name), androidLiteRtLmLibraries);
      for (final lib in libraries) {
        final bytes = await File.fromUri(lib.file).readAsBytes();
        expect(bytes.take(6), [0x7f, 0x45, 0x4c, 0x46, 2, 1]);
        expect(bytes.sublist(18, 20), [183, 0]); // ELF EM_AARCH64.
      }
    },
    skip: Platform.environment['OMNIX_VERIFY_ANDROID_DOWNLOAD'] != '1',
    timeout: const Timeout(Duration(minutes: 4)),
  );

  final archiveOverride = Platform.environment['OMNIX_TEST_ANDROID_ARCHIVE'];
  final candidate = archiveOverride != null
      ? File(archiveOverride)
      : File.fromUri(
          Directory.current.uri.resolve(
            '.local-native/litertlm-android-0.18.0.tar.gz',
          ),
        );
  test(
    'CPU archive cannot masquerade as a GPU distribution',
    () async {
      final directory = await Directory.systemTemp.createTemp(
        'omnix-android-profile-',
      );
      addTearDown(() => directory.delete(recursive: true));
      await expectLater(
        prepareAndroidLiteRtLmBundle(
          directory.uri,
          sourceArchive: candidate,
          backends: ['gpu'],
        ),
        throwsStateError,
      );
      expect(directory.listSync(), isEmpty);
    },
    skip: !candidate.existsSync(),
  );
  test(
    'pinned candidate extracts exactly its two runtime libraries',
    () async {
      final directory = await Directory.systemTemp.createTemp('omnix-bundle-');
      addTearDown(() => directory.delete(recursive: true));
      final libraries = await prepareAndroidLiteRtLmBundle(
        directory.uri,
        sourceArchive: candidate,
      );
      expect(
        libraries.map((library) => library.name),
        androidLiteRtLmLibraries,
      );
      for (final library in libraries) {
        final bytes = await File.fromUri(library.file).readAsBytes();
        expect(bytes.take(4), [0x7f, 0x45, 0x4c, 0x46]);
      }
    },
    skip: !candidate.existsSync()
        ? 'Pinned local qualification archive absent'
        : false,
  );
  test('rejects an untrusted Android runtime before extraction', () async {
    final directory = await Directory.systemTemp.createTemp('omnix-archive-');
    addTearDown(() => directory.delete(recursive: true));
    final archive = File.fromUri(directory.uri.resolve('invalid.tar.gz'));
    await archive.writeAsBytes([1, 2, 3]);
    await expectLater(
      prepareAndroidLiteRtLmBundle(directory.uri, sourceArchive: archive),
      throwsStateError,
    );
    expect(
      await Directory.fromUri(
        directory.uri.resolve('android-runtime/'),
      ).exists(),
      isFalse,
    );
  });
  test(
    'external constraint owner bundles only the pinned engine',
    () async {
      final directory = await Directory.systemTemp.createTemp('omnix-engine-');
      addTearDown(() => directory.delete(recursive: true));
      final libraries = await prepareAndroidLiteRtLmBundle(
        directory.uri,
        sourceArchive: candidate,
        includeConstraintProvider: false,
      );
      expect(libraries.map((library) => library.name), ['liblitert-lm.so']);
      expect(
        File.fromUri(
          directory.uri.resolve(
            'android-runtime/libGemmaModelConstraintProvider.so',
          ),
        ).existsSync(),
        isFalse,
      );
    },
    skip: !candidate.existsSync()
        ? 'Pinned local qualification archive absent'
        : false,
  );
  test('platform selection is explicit and leaves Windows unchanged', () {
    final defines = <String, Object?>{
      'runtimes': ['litertlm', 'llamacpp'],
      'embeddings': true,
      'android': {
        'runtimes': ['litertlm'],
        'embeddings': false,
      },
    };
    expect(coreTargetDefines(defines, 'windows')['runtimes'], [
      'litertlm',
      'llamacpp',
    ]);
    final android = coreTargetDefines(defines, 'android');
    expect(selectRuntimeFeatures(android), ['litertlm']);
    expect(android['embeddings'], false);
    expect(defines['embeddings'], true);
  });
  test('rejects malformed platform configuration', () {
    expect(
      () => coreTargetDefines({'android': true}, 'android'),
      throwsArgumentError,
    );
    expect(
      () => coreTargetDefines({
        'android': {'unknown': true},
      }, 'android'),
      throwsArgumentError,
    );
  });
}
