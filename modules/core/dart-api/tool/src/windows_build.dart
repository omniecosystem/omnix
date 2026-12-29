// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:hooks/hooks.dart';

import 'windows_crt.dart';

Map<String, String> windowsEnvironment(
  Map<String, String> environment, {
  required bool llamaCpp,
}) => {
  ...staticWindowsCrt(environment),
  if (llamaCpp) 'CMAKE_GENERATOR_x86_64_pc_windows_msvc': 'NMake Makefiles',
};

// Keep both llama.cpp compiler probes and SentencePiece object paths within
// NMake limits. Independent hook configurations must retain separate caches.
Uri windowsCache(String? profile, Uri sharedOutput) {
  if (profile == null || profile.isEmpty) {
    throw StateError('Windows CMake build needs USERPROFILE.');
  }
  final key = sha256
      .convert(utf8.encode(sharedOutput.toString()))
      .toString()
      .substring(0, 12);
  return Directory(profile).uri.resolve('.omnix/c/$key/');
}

Future<BuildInput> windowsBuildInput(
  BuildInput input, {
  required bool llamaCpp,
  required bool embeddings,
}) async {
  if (!llamaCpp && !embeddings) return input;
  final cache = Directory.fromUri(
    windowsCache(
      Platform.environment['USERPROFILE'],
      input.outputDirectoryShared,
    ),
  );
  await cache.create(recursive: true);
  return BuildInput({...input.json, 'out_dir_shared': cache.path});
}
