part of 'sqlite_database.dart';

extension _GraphTransport on OmnixSqliteDatabase {
  Future<Map<String, dynamic>> _memoryRequest(
    String operation,
    Map<String, Object?> value,
  ) {
    final payload = jsonEncode(value);
    return _enqueue(() async {
      await _open();
      return Map<String, dynamic>.from(
        jsonDecode(await _transport.request(_id!, operation, payload)) as Map,
      );
    });
  }
}

typedef GraphNode = ({String id, String kind, String label});
typedef GraphEdge = ({String fromId, String predicate, String toId});
typedef GraphEvidence = ({
  String sourceKey,
  String version,
  int observedAt,
  String content,
  int distance,
});

/// A namespace on a borrowed SQLite connection. The caller closes the database.
final class OmnixGraph {
  const OmnixGraph(this._db, {required this.namespace});
  final OmnixSqliteDatabase _db;
  final String namespace;

  /// Replaces all evidence for one source in a single transaction.
  Future<void> project({
    required String sourceKey,
    required String version,
    required int observedAt,
    required String content,
    required List<GraphNode> nodes,
    required List<GraphEdge> edges,
  }) async {
    await _db._memoryRequest('memory-project', {
      'namespace': namespace,
      'source_key': sourceKey,
      'version': version,
      'observed_at': observedAt,
      'content': content,
      'nodes': [
        for (final node in nodes)
          {'id': node.id, 'kind': node.kind, 'label': node.label},
      ],
      'edges': [
        for (final edge in edges)
          {
            'from_id': edge.fromId,
            'predicate': edge.predicate,
            'to_id': edge.toId,
          },
      ],
    });
  }

  /// Return bounded source evidence with the shortest traversal distance.
  Future<List<GraphEvidence>> neighborhood({
    required List<String> seeds,
    required List<String> predicates,
    required int since,
    int depth = 2,
    int limit = 8,
  }) async {
    final reply = await _db._memoryRequest('memory-neighborhood', {
      'namespace': namespace,
      'seeds': seeds,
      'predicates': predicates,
      'since': since,
      'depth': depth,
      'limit': limit,
    });
    return [
      for (final row in _rows(reply, 'sources'))
        (
          sourceKey: row['source_key'] as String,
          version: row['version'] as String,
          observedAt: row['observed_at'] as int,
          content: row['content'] as String,
          distance: row['distance'] as int,
        ),
    ];
  }

  Future<void> deleteSource(String sourceKey) async {
    await _db._memoryRequest('memory-delete', {
      'namespace': namespace,
      'source_key': sourceKey,
    });
  }

  /// A profile's partition size must remain stable across restarts.
  GraphIndex index(String profile, {int partChars = 600}) =>
      GraphIndex._(this, profile, partChars);
}

Iterable<Map<String, dynamic>> _rows(
  Map<String, dynamic> reply,
  String field,
) => (reply[field] as List).cast<Map<String, dynamic>>();
