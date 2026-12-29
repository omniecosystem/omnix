// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';

import 'package:test/test.dart';

import '../tool/src/windows_build.dart';

void main() {
  test('NMake is scoped to llama.cpp source builds', () {
    const key = 'CMAKE_GENERATOR_x86_64_pc_windows_msvc';
    expect(windowsEnvironment({}, llamaCpp: false), isNot(contains(key)));
    expect(windowsEnvironment({}, llamaCpp: true)[key], 'NMake Makefiles');
  });

  test('short cache preserves the configuration identity', () {
    final profile = Directory.systemTemp.path;
    final output = Uri.directory('/workspace/example/.dart_tool/shared/');
    final cache = windowsCache(profile, output);
    expect(cache, windowsCache(profile, output));
    expect(cache, isNot(windowsCache(profile, output.resolve('other/'))));
    expect(cache.path, matches(RegExp(r'/[.]omnix/c/[0-9a-f]{12}/$')));
    expect(() => windowsCache(null, output), throwsStateError);
  });
}
