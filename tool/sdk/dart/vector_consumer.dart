// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';
import 'package:omnix_storage/omnix_storage.dart';

void check(bool condition, String message) {
  if (!condition) throw StateError(message);
}

Future<void> main() async {
  final root = await Directory.systemTemp.createTemp('omnix-vector-');
  OmnixVectorStore open([String id = 'test-embedding']) => OmnixVectorStore(
    path: root.path,
    profile: OmnixVectorProfile(id: id, dimension: 3),
  );
  final db = open();
  try {
    final one = BigInt.one;
    final two = BigInt.two;
    await db.upsert(
      id: one,
      embedding: [1, 0, 0],
      metadata: {'source': 'note', 'text': 'Ewé ∞'},
    );
    await db.upsert(
      id: two,
      embedding: [0, 1, 0],
      metadata: {'source': 'book'},
    );
    await db.flush();
    final hits = await db.searchSimilar(queryEmbedding: [1, 0, 0], topK: 1);
    check(
      hits.single.id == one && hits.single.similarity > 0.99,
      'cosine ranking',
    );
    final filtered = await db.searchSimilar(
      queryEmbedding: [1, 0, 0],
      topK: 1,
      filterField: 'source',
      filterValue: 'book',
    );
    check(filtered.single.id == two, 'filter before top-k');
    await db.close();
    final wrong = open('wrong-space');
    try {
      await wrong.initialize();
      throw StateError('incompatible profile accepted');
    } on VectorFailure catch (e) {
      check(e.code == -2 && e.message.contains('mismatch'), 'profile error');
    } finally {
      await wrong.close();
    }
    final reopened = open();
    try {
      check(
        (await reopened.readMetadata(one))?['text'] == 'Ewé ∞',
        'metadata after reopen',
      );
      await reopened.remove(one);
      check(await reopened.readMetadata(one) == null, 'delete');
      check(
        (await reopened.searchSimilar(queryEmbedding: [0, 1, 0])).single.id ==
            two,
        'remaining point',
      );
      await reopened.clear();
      check(
        (await reopened.searchSimilar(queryEmbedding: [0, 1, 0])).isEmpty,
        'clear',
      );
    } finally {
      await reopened.close();
    }
  } finally {
    await db.close();
    await root.delete(recursive: true);
  }
  print(
    'PASS Qdrant ranking, filtering, persistence, profile rejection, removal and clear',
  );
}
