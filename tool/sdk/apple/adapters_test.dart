// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:omnix_storage/graph.dart';
import 'package:omnix_storage/omnix_storage.dart';
import 'package:omnix_storage/snapshots.dart';

import 'sqlite_test.dart' as sqlite;

void main() {
  sqlite.main();
  testWidgets('SQLite graph and snapshot adapters persist after reopen', (
    tester,
  ) async {
    await tester.runAsync(() async {
      final root = await Directory.systemTemp.createTemp('storage-adapters-');
      try {
        await verifyGraph(root.uri.resolve('graph.db').toFilePath());
        await verifySnapshots(root.uri.resolve('snapshots.db').toFilePath());
      } finally {
        await root.delete(recursive: true);
      }
    });
  });
}

Future<void> verifyGraph(String path) async {
  final db = OmnixSqliteDatabase(path: path);
  try {
    await OmnixGraph(db, namespace: 'notes').project(
      sourceKey: 'one',
      version: 'v1',
      observedAt: 100,
      content: 'Lomé',
      nodes: [
        (id: 'event', kind: 'event', label: 'Meeting'),
        (id: 'place', kind: 'city', label: 'Lomé'),
      ],
      edges: [(fromId: 'event', predicate: 'in', toId: 'place')],
    );
  } finally {
    await db.close();
  }
  final reopened = OmnixSqliteDatabase(path: path);
  try {
    final graph = OmnixGraph(reopened, namespace: 'notes');
    final hits = await graph.neighborhood(
      seeds: ['place'],
      predicates: ['in'],
      since: 0,
    );
    expect(hits.single.content, 'Lomé');
  } finally {
    await reopened.close();
  }
}

Future<void> verifySnapshots(String path) async {
  const snapshot =
      '{"schemaVersion":1,"record":{"id":"chat",'
      '"updatedAt":"2026-01-01T00:00:00Z"},"messages":[]}';
  final store = OmnixConversationSnapshotStore(path: path);
  try {
    await store.writeSerializedSnapshot(snapshot);
  } finally {
    await store.close();
  }
  final reopened = OmnixConversationSnapshotStore(path: path);
  try {
    expect(await reopened.readSerializedSnapshot('chat'), snapshot);
    await reopened.delete('chat');
    expect(await reopened.readSerializedSnapshot('chat'), isNull);
  } finally {
    await reopened.close();
  }
}
