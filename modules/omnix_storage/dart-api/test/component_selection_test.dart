// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'package:test/test.dart';
import '../tool/src/component_selection.dart';

void main() {
  group('optional SQLite adapters', () {
    test('selects only requested adapters in a stable order', () {
      expect(
        selectStorageFeatures({
          'engines': ['sqlite'],
          'adapters': ['snapshots', 'graph'],
        }),
        ['graph', 'snapshots', 'sqlite'],
      );
      expect(
        selectStorageFeatures({
          'engines': ['sqlite'],
          'adapters': ['graph'],
        }),
        ['graph', 'sqlite'],
      );
    });
    test('rejects invalid adapters and missing SQLite', () {
      for (final value in [
        ['workflow'],
        ['graph', 'graph'],
        [1],
        'graph',
      ]) {
        expect(
          () => selectStorageFeatures({
            'engines': ['sqlite'],
            'adapters': value,
          }),
          throwsArgumentError,
        );
      }
      expect(
        () => selectStorageFeatures({
          'engines': ['qdrant'],
          'adapters': ['snapshots'],
        }),
        throwsArgumentError,
      );
    });
  });
  test('each component is independently selected, with no default', () {
    expect(() => selectStorageFeatures({}), throwsArgumentError);
    expect(
      selectStorageFeatures({
        'engines': ['sqlite'],
      }),
      ['sqlite'],
    );
    expect(
      selectStorageFeatures({
        'engines': ['qdrant'],
      }),
      ['qdrant'],
    );
    expect(
      selectStorageFeatures({
        'engines': ['qdrant', 'sqlite'],
      }),
      ['sqlite', 'qdrant'],
    );
  });
  test('rejects empty, unknown, duplicate and malformed selections', () {
    for (final value in [
      <String>[],
      ['unknown'],
      ['sqlite', 'sqlite'],
      [1],
      'sqlite',
      true,
    ]) {
      expect(
        () => selectStorageFeatures({'engines': value}),
        throwsArgumentError,
      );
    }
  });
}
