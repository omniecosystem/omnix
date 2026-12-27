// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'package:flutter_test/flutter_test.dart';

import 'adapters_test.dart' as adapters;
import 'vector_consumer.dart' as vector;

void main() {
  adapters.main();
  testWidgets('Qdrant ranks, filters and reopens the same index', (
    tester,
  ) async {
    await tester.runAsync(vector.main);
  });
}
