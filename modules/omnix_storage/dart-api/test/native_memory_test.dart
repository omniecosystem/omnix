import 'dart:io';
import 'package:omnix_storage/omnix_storage.dart';
import 'package:path/path.dart' as p;
import 'package:test/test.dart';

void main() {
  test(
    'native graph projection traverses and retracts evidence through Dart',
    () async {
      final directory = await Directory.systemTemp.createTemp(
        'omnix-memory-test-',
      );
      final db = OmnixSqliteDatabase(
        path: p.join(directory.path, 'memory.sqlite'),
      );
      try {
        await db.projectMemory({
          'namespace': 'fixture',
          'source_key': 'one',
          'version': 'v1',
          'observed_at': 100,
          'content': 'Example evidence',
          'nodes': [
            {'id': 'event', 'kind': 'observation', 'label': 'Example'},
            {'id': 'thread', 'kind': 'conversation', 'label': 'Conversation'},
          ],
          'edges': [
            {
              'from_id': 'event',
              'predicate': 'in-conversation',
              'to_id': 'thread',
            },
          ],
        });
        Future<Map<String, dynamic>> read() => db.memoryNeighborhood(
          namespace: 'fixture',
          seeds: ['thread'],
          predicates: ['in-conversation'],
          since: 0,
        );
        expect((await read())['sources'], hasLength(1));
        final pending = await db.memoryIndex({
          'action': 'pending',
          'namespace': 'fixture',
          'profile': 'fixture-profile',
        });
        final point =
            ((pending['parts'] as List).single as Map)['point_id'] as String;
        expect(
          (await db.memoryIndex({
            'action': 'ack',
            'namespace': 'fixture',
            'profile': 'fixture-profile',
            'point_id': point,
          }))['accepted'],
          true,
        );
        await db.deleteMemorySource('fixture', 'one');
        expect((await read())['sources'], isEmpty);
        expect(
          (await db.memoryIndex({
            'action': 'stale',
            'namespace': 'fixture',
            'profile': 'fixture-profile',
          }))['point_ids'],
          contains(point),
        );
      } finally {
        await db.close();
        await directory.delete(recursive: true);
      }
    },
    skip: !Platform.isWindows && !Platform.isLinux && !Platform.isMacOS,
  );
}
