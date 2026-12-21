// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';
import 'package:archive/archive.dart';
import 'package:crypto/crypto.dart';

import 'native_asset.dart';

// Legacy unversioned C ABI. Newer releases require different bindings.
const androidCpuArchive = 'litertlm-android_arm64.tar.gz';
const androidCpuDigest =
    'd7ed14f761905cfe50bc06e3693e9abf934a96584c869410a78dfaef26080e62';

Future<File> fetchAndroidCpuRuntime({
  Directory? mirror,
  bool offline = false,
}) => acquireAsset(
  url: Uri.parse(
    'https://github.com/DenisovAV/flutter_edge_ai/releases/download/'
    'native-v0.18.0-h/$androidCpuArchive',
  ),
  name: androidCpuArchive,
  digest: androidCpuDigest,
  mirror: mirror,
  offline: offline,
);

const androidLiteRtLmSha256 =
    '276d3d50b2b9511e03c1cc136b5ad44d1e09a4e848c9dceefcaf63f8e0f6112b';
const androidLiteRtLmGpuSha256 =
    'f5ee2a511a64ffc4c4fc21bc5bcbb0935a49d6dcda2e528392a5a7e841e15b47';
const androidLiteRtLmPrefillSha256 =
    '3e660389486115dd7f7123d1d1593234ef5e8079cc9cde4dcc6b0e2e9f0e0c55';
const androidLiteRtLmGpuPrefillSha256 =
    '5b8154e11ab4cfb284ba92962baabd67eeb7f3b44354d3a462206ec7fcdaeaf5';
const androidLiteRtLmInteractiveSha256 =
    'e2642c025d698ac3672c9f4697ef41909450c121dd57ae5bb989ddd961c059fe';
const androidLiteRtLmRewindSha256 =
    '0316b0e6f7d6fa4e9d504568b437584c29b4bf33fe6a791060fa7d0eac898b98';
const androidLiteRtLmLibraries = [
  'liblitert-lm.so',
  'libGemmaModelConstraintProvider.so',
];
const androidLiteRtLmGpuLibraries = [
  ...androidLiteRtLmLibraries,
  'libLiteRtGpuAccelerator.so',
  'libLiteRtOpenClAccelerator.so',
  'libLiteRtTopKOpenClSampler.so',
  'libLiteRtTopKWebGpuSampler.so',
  'libLiteRtWebGpuAccelerator.so',
  'libwebgpu_dawn.so',
];
const androidLiteRtLmOpenClLibraries = [
  ...androidLiteRtLmLibraries,
  'libLiteRtOpenClAccelerator.so',
  'libLiteRtTopKOpenClSampler.so',
];

List<String> androidLiteRtLmBundleLibraries(
  Object? backends, {
  bool openClOnly = false,
}) {
  final selected = backends ?? const ['cpu'];
  if (selected is! List ||
      selected.isEmpty ||
      selected.toSet().length != selected.length ||
      selected.any(
        (value) => value != 'cpu' && value != 'gpu' && value != 'npu',
      )) {
    throw ArgumentError(
      'litertlm_backends must select unique cpu, gpu or npu backends.',
    );
  }
  if (selected.contains('npu')) {
    throw UnsupportedError(
      'Automatic Android NPU packaging requires a separately qualified vendor distribution.',
    );
  }
  return selected.contains('gpu')
      ? (openClOnly
            ? androidLiteRtLmOpenClLibraries
            : androidLiteRtLmGpuLibraries)
      : androidLiteRtLmLibraries;
}

Future<void> verifyAndroidLiteRtLmArchive(
  File archive, {
  Object? backends,
}) async {
  final libraries = androidLiteRtLmBundleLibraries(backends);
  final digest = await sha256.bind(archive.openRead()).first;
  _checkDigest(digest, libraries);
}

void _checkDigest(Digest digest, List<String> libraries) {
  final expected = libraries.contains('libLiteRtOpenClAccelerator.so')
      ? [
          androidLiteRtLmGpuSha256,
          androidLiteRtLmGpuPrefillSha256,
          androidLiteRtLmInteractiveSha256,
          androidLiteRtLmRewindSha256,
        ]
      : [androidLiteRtLmSha256, androidLiteRtLmPrefillSha256, androidCpuDigest];
  if (!expected.contains(digest.toString())) {
    throw StateError(
      'Android LiteRT-LM checksum mismatch; refusing to bundle.',
    );
  }
}

Future<List<({String name, Uri file})>> prepareAndroidLiteRtLmBundle(
  Uri output, {
  required File sourceArchive,
  bool includeConstraintProvider = true,
  Object? backends,
}) async {
  final bytes = await sourceArchive.readAsBytes();
  final digest = sha256.convert(bytes);
  final requiredLibraries = androidLiteRtLmBundleLibraries(
    backends,
    openClOnly: [
      androidLiteRtLmInteractiveSha256,
      androidLiteRtLmRewindSha256,
    ].contains(digest.toString()),
  );
  _checkDigest(digest, requiredLibraries);
  final archive = TarDecoder().decodeBytes(GZipDecoder().decodeBytes(bytes));
  final result = <({String name, Uri file})>[];
  for (final name in requiredLibraries) {
    if (!includeConstraintProvider &&
        name == 'libGemmaModelConstraintProvider.so') {
      continue;
    }
    // Preserve the filename expected by the published Rust bridge.
    final upstream = digest.toString() == androidCpuDigest;
    final source = upstream
        ? (name == 'liblitert-lm.so' ? 'libLiteRtLm.so' : name)
        : 'lib/arm64-v8a/$name';
    final entries = archive.files
        .where((entry) => entry.name == './$source' || entry.name == source)
        .toList();
    if (entries.length != 1 ||
        !entries.single.isFile ||
        entries.single.isSymbolicLink ||
        entries.single.content.isEmpty) {
      throw StateError('Android runtime archive lacks a regular $name.');
    }
    // Destinations come only from our allowlist, never archive entry paths.
    final destination = File.fromUri(output.resolve('android-runtime/$name'));
    await destination.parent.create(recursive: true);
    await destination.writeAsBytes(entries.single.content);
    result.add((name: name, file: destination.uri));
  }
  return result;
}
