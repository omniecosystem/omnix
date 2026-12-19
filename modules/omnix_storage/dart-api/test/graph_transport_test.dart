import 'dart:convert';
import 'package:omnix_storage/omnix_storage.dart';
import 'package:omnix_storage/graph.dart';
import 'package:test/test.dart';

class Transport implements OmnixSqliteTransport {
  final calls = <String>[];
  final payloads = <Map<String, dynamic>>[];
  bool closed = false;
  @override
  Future<BigInt> open(String path) async => BigInt.one;
  @override
  Future<String> request(BigInt id, String operation, String payload) async {
    calls.add(operation);
    payloads.add(jsonDecode(payload) as Map<String, dynamic>);
    return '{"sources":[]}';
  }

  @override
  Future<void> close(BigInt id) async {
    closed = true;
  }
}

void main() {
  test(
    'graph API snapshots arguments and shares the serialized native connection',
    () async {
      final transport = Transport();
      final db = OmnixSqliteDatabase(
        path: 'unused.sqlite',
        transport: transport,
      );
      final graph = OmnixGraph(db, namespace: 'test');
      final nodes = <GraphNode>[(id: 'one', kind: 'note', label: 'original')];
      final pending = graph.project(
        sourceKey: 'original',
        version: '1',
        observedAt: 1,
        content: 'one',
        nodes: nodes,
        edges: [],
      );
      nodes.clear();
      await pending;
      await graph.neighborhood(
        seeds: ['one'],
        predicates: ['related'],
        since: 0,
      );
      await graph.deleteSource('original');
      expect(transport.payloads.first['nodes'], hasLength(1));
      await db.close();
      expect(transport.calls, [
        'memory-project',
        'memory-neighborhood',
        'memory-delete',
      ]);
      expect(transport.payloads.first['source_key'], 'original');
      expect(transport.payloads[1]['depth'], 2);
      expect(transport.closed, isTrue);
    },
  );
}
