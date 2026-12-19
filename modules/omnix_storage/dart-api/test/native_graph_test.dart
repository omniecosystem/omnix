import 'dart:io';
import 'package:omnix_storage/omnix_storage.dart';
import 'package:omnix_storage/graph.dart';
import 'package:path/path.dart' as p;
import 'package:test/test.dart';

import 'native_test_support.dart';

void main() {
  test(
    'native graph projection traverses and retracts evidence through Dart',
    () async {
      await loadTestBridge();
      final directory = await Directory.systemTemp.createTemp(
        'omnix-memory-test-',
      );
      final db = OmnixSqliteDatabase(
        path: p.join(directory.path, 'memory.sqlite'),
      );
      try {
        final graph = OmnixGraph(db, namespace: 'fixture');
        await graph.project(
          sourceKey: 'one',
          version: 'v1',
          observedAt: 100,
          content: 'Example evidence',
          nodes: [
            (id: 'event', kind: 'observation', label: 'Example'),
            (id: 'thread', kind: 'conversation', label: 'Conversation'),
          ],
          edges: [
            (fromId: 'event', predicate: 'in-conversation', toId: 'thread'),
          ],
        );
        Future<List<GraphEvidence>> read() => graph.neighborhood(
          seeds: ['thread'],
          predicates: ['in-conversation'],
          since: 0,
        );
        expect((await read()).single.content, 'Example evidence');
        final index = graph.index('fixture-profile');
        expect((await index.status()).hasPending, isTrue);
        final part = (await index.pending()).single;
        expect(part.text, 'Example evidence');
        expect(await index.acknowledge(part.pointId), isTrue);
        expect((await index.validate(part.pointId)).single, (
          sourceKey: 'one',
          version: 'v1',
        ));
        expect(await index.forget(part.pointId), isFalse);
        await graph.deleteSource('one');
        expect(await read(), isEmpty);
        expect(await index.validate(part.pointId), isEmpty);
        expect(await index.stale(), contains(part.pointId));
        expect(await index.forget(part.pointId), isTrue);
        expect(await index.stale(), isEmpty);
      } finally {
        await db.close();
        await directory.delete(recursive: true);
      }
    },
    skip: !Platform.isWindows && !Platform.isLinux && !Platform.isMacOS,
  );
}
