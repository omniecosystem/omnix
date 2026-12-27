// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:omnix_storage/omnix_storage.dart';

const dimension = 384;
const count = 256;

void check(bool valid, String operation) {
  if (!valid) throw StateError('Vector check failed for $operation');
}

Future<Map<String, int>> measure(Future<void> Function(int) action) async {
  final samples = <int>[];
  for (var i = 0; i < count; i++) {
    final timer = Stopwatch()..start();
    await action(i);
    samples.add(timer.elapsedMicroseconds);
  }
  samples.sort();
  return {
    for (final p in [50, 95]) 'p${p}Us': samples[(count * p / 100).ceil() - 1],
  };
}

/// Run each phase in a fresh process. The other transport can reopen the
/// index between phases. The caller owns and cleans the temporary directory.
Future<void> main(List<String> args) async {
  final [phase, root] = args;
  final directory = Directory(root);
  if (!File.fromUri(directory.uri.resolve('.vector-benchmark')).existsSync()) {
    throw ArgumentError('Use the temporary directory created by the runner');
  }
  final path = directory.uri.resolve('index').toFilePath();
  if (!['write', 'read', 'verify'].contains(phase)) {
    throw ArgumentError('Expected write, read or verify');
  }
  final random = Random(42);
  final vectors = List.generate(
    count,
    (_) => List.generate(dimension, (_) => random.nextDouble() * 2 - 1),
  );
  final store = OmnixVectorStore(
    path: path,
    profile: OmnixVectorProfile(id: 'synthetic-v1', dimension: dimension),
  );
  final metrics = <String, Object>{'phase': phase};
  try {
    final clock = Stopwatch()..start();
    await store.initialize();
    metrics['openUs'] = clock.elapsedMicroseconds;
    switch (phase) {
      case 'write':
        metrics['insert'] = await measure(
          (i) => store.upsert(
            id: BigInt.from(i + 1),
            embedding: vectors[i],
            metadata: {'group': '${i % 2}', 'text': 'Ewé ∞ $i'},
          ),
        );
        clock.reset();
        await store.flush();
        metrics['flushUs'] = clock.elapsedMicroseconds;
      case 'read':
        Future<void> search(int i, bool filtered) async {
          final hits = await store.searchSimilar(
            queryEmbedding: vectors[i],
            topK: 5,
            filterField: filtered ? 'group' : null,
            filterValue: filtered ? '${i % 2}' : null,
          );
          check(
            hits.length == 5 &&
                hits.first.id == BigInt.from(i + 1) &&
                hits.first.similarity > 0.99,
            'ranking',
          );
          check(hits.first.metadata['text'] == 'Ewé ∞ $i', 'metadata');
          if (filtered) {
            check(
              hits.every((h) => h.metadata['group'] == '${i % 2}'),
              'filter',
            );
          }
        }
        for (final filtered in [false, true]) {
          for (var i = 0; i < 10; i++) {
            await search(i, filtered);
          }
          metrics[filtered ? 'filtered' : 'search'] = await measure(
            (i) => search(i, filtered),
          );
        }
        await store.remove(BigInt.one);
      case 'verify':
        check(await store.readMetadata(BigInt.one) == null, 'persisted delete');
        check(
          (await store.readMetadata(BigInt.two))?['text'] == 'Ewé ∞ 1',
          'unaffected record',
        );
    }
  } finally {
    await store.close();
  }
  print(jsonEncode(metrics));
}
