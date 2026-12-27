// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'package:flutter_test/flutter_test.dart';

import 'sqlite_test.dart' as sqlite;
import 'vector_consumer.dart' as vector;

void main() {
  sqlite.main();
  testWidgets('Qdrant ranks, filters and reopens the same index', (
    tester,
  ) async {
    await tester.runAsync(vector.main);
  });
}
