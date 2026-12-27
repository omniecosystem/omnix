// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'package:test/test.dart';
import '../hook/component_selection.dart';

void main() {
  test('pairing SQLite is opt-in and requires the Android SDK host', () {
    final defines = <String, Object?>{
      'protocols': ['matter'],
      'matter_backend': 'android_host',
    };
    expect(selectNexusFeatures(defines, android: true), ['matter-android']);
    expect(
      selectNexusFeatures({
        ...defines,
        'pairing_storage': 'sqlite',
      }, android: true),
      ['matter-pairing-sqlite', 'matter-android'],
    );
    for (final value in ['drift', false, true]) {
      expect(
        () => selectNexusFeatures({
          ...defines,
          'pairing_storage': value,
        }, android: true),
        throwsArgumentError,
      );
    }
    expect(
      () => selectNexusFeatures({
        'protocols': ['a2a'],
        'pairing_storage': 'sqlite',
      }, android: true),
      throwsArgumentError,
    );
    expect(
      () => selectNexusFeatures({
        'protocols': ['matter'],
        'matter_backend': 'windows_controller',
        'pairing_storage': 'sqlite',
      }, windows: true),
      throwsArgumentError,
    );
    expect(
      selectNexusFeatures({
        'protocols': ['a2a', 'matter'],
        'android': <String, Object?>{
          'matter_backend': 'android_host',
          'pairing_storage': 'sqlite',
        },
      }, android: true),
      ['matter-pairing-sqlite', 'a2a', 'matter-android'],
    );
  });
  test(
    'Windows controller is explicit and never falls back across targets',
    () {
      final defines = <String, Object?>{
        'protocols': ['matter'],
        'matter_backend': 'windows_controller',
      };
      expect(selectNexusFeatures(defines, windows: true), ['matter-process']);
      expect(() => selectNexusFeatures(defines), throwsArgumentError);
      expect(
        () => selectNexusFeatures(defines, android: true),
        throwsArgumentError,
      );
      expect(
        () => selectNexusFeatures({
          ...defines,
          'protocols': ['a2a'],
        }, windows: true),
        throwsArgumentError,
      );
    },
  );
  test('platform overrides select independent Matter hosts', () {
    final defines = <String, Object?>{
      'protocols': ['a2a', 'matter'],
      'windows': <String, Object?>{'matter_backend': 'windows_controller'},
      'android': <String, Object?>{'matter_backend': 'android_host'},
    };
    expect(selectNexusFeatures(defines, windows: true), [
      'a2a',
      'matter-process',
    ]);
    expect(selectNexusFeatures(defines, android: true), [
      'a2a',
      'matter-android',
    ]);
  });
  test('each component is independently selected, with no default', () {
    expect(() => selectNexusFeatures({}), throwsArgumentError);
    expect(
      selectNexusFeatures({
        'protocols': ['a2a'],
      }),
      ['a2a'],
    );
    expect(
      selectNexusFeatures({
        'protocols': ['matter'],
      }),
      ['matter'],
    );
    expect(
      selectNexusFeatures({
        'protocols': ['matter', 'a2a'],
      }),
      ['a2a', 'matter'],
    );
  });
  test('rejects empty, unknown, duplicate and malformed selections', () {
    for (final value in [
      [],
      ['unknown'],
      ['a2a', 'a2a'],
      [1],
      'a2a',
      true,
    ]) {
      expect(
        () => selectNexusFeatures({'protocols': value}),
        throwsArgumentError,
      );
    }
  });
  test('rejects the retired experimental_matter setting', () {
    for (final defines in <Map<String, Object?>>[
      {'experimental_matter': true},
      {
        'protocols': ['matter'],
        'experimental_matter': false,
      },
      {
        'protocols': ['matter'],
        'android': <String, Object?>{'experimental_matter': true},
      },
    ]) {
      expect(
        () => selectNexusFeatures(defines, android: true),
        throwsArgumentError,
      );
    }
  });
  test('rejects malformed platform overrides before feature selection', () {
    for (final value in [false, 'android_host', <String>[]]) {
      expect(
        () => selectNexusFeatures({
          'protocols': ['a2a'],
          'android': value,
        }, android: true),
        throwsArgumentError,
      );
    }
  });
}
