part of 'sqlite_database.dart';

typedef SourceRevision = ({String sourceKey, String version});
typedef IndexPart = ({
  String sourceKey,
  String version,
  int part,
  String pointId,
  String text,
});

/// Durable receipts for an external index. This adapter never runs a model.
final class GraphIndex {
  const GraphIndex._(this._graph, this.profile, this.partChars);
  final OmnixGraph _graph;
  final String profile;
  final int partChars;

  Future<Map<String, dynamic>> _request(
    String action, {
    int since = 0,
    int limit = 4,
    String? pointId,
    List<String>? sources,
  }) => _graph._db._memoryRequest('memory-index', {
    'action': action,
    'namespace': _graph.namespace,
    'profile': profile,
    'part_chars': partChars,
    'since': since,
    'limit': limit,
    'point_id': ?pointId,
    'sources': ?sources,
  });

  Future<({bool hasPending, bool hasStale})> status({
    int since = 0,
    List<String>? sources,
  }) async {
    final result = await _request('status', since: since, sources: sources);
    return (
      hasPending: result['has_pending'] as bool,
      hasStale: result['has_stale'] as bool,
    );
  }

  Future<List<IndexPart>> pending({
    int since = 0,
    int limit = 4,
    List<String>? sources,
  }) async {
    final result = await _request(
      'pending',
      since: since,
      limit: limit,
      sources: sources,
    );
    return [
      for (final row in _rows(result, 'parts'))
        (
          sourceKey: row['source_key'] as String,
          version: row['version'] as String,
          part: row['part'] as int,
          pointId: row['point_id'] as String,
          text: row['text'] as String,
        ),
    ];
  }

  /// Acknowledge only after the external index has persisted the vector.
  Future<bool> acknowledge(String pointId) async =>
      (await _request('ack', pointId: pointId))['accepted'] as bool;

  Future<List<SourceRevision>> validate(String pointId, {int since = 0}) async {
    final result = await _request('validate', pointId: pointId, since: since);
    return [
      for (final row in _rows(result, 'sources'))
        (
          sourceKey: row['source_key'] as String,
          version: row['version'] as String,
        ),
    ];
  }

  Future<List<String>> stale({int since = 0, int limit = 4}) async {
    final result = await _request('stale', since: since, limit: limit);
    return (result['point_ids'] as List).cast<String>();
  }

  /// Remove the receipt only after deleting the stale vector.
  Future<bool> forget(String pointId, {int since = 0}) async =>
      (await _request('forget', pointId: pointId, since: since))['forgotten']
          as bool;
}
