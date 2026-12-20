import 'dart:convert';
import 'dart:isolate';
import 'dart:typed_data';

import 'sqlite_statement.dart';
import 'sqlite_values.dart';

const _backgroundThreshold = 64 * 1024;

List<OmnixSqliteStatement> snapshotSqliteCommands(
  List<OmnixSqliteStatement> statements,
) => [
  for (final statement in statements)
    OmnixSqliteStatement(
      statement.sql,
      parameters: [for (final value in statement.parameters) _snapshot(value)],
      query: statement.query,
      rowLimit: statement.rowLimit,
    ),
];

Object? _snapshot(Object? value) {
  if (value is Uint8List) return Uint8List.fromList(value);
  encodeSqliteValue(value); // Validate without copying or serializing media.
  return value;
}

Future<String> encodeSqliteCommands(
  List<OmnixSqliteStatement> commands, {
  required bool batch,
}) async {
  var size = 0;
  for (final command in commands) {
    size += command.sql.length;
    for (final value in command.parameters) {
      if (value is Uint8List) size += value.length;
      if (value is String) size += value.length;
    }
  }
  if (size > _backgroundThreshold) {
    return Isolate.run(() => _encode(commands, batch));
  }
  return _encode(commands, batch);
}

String _encode(List<OmnixSqliteStatement> commands, bool batch) => jsonEncode(
  batch ? commands.map((c) => c.toJson()).toList() : commands.single.toJson(),
);

Future<OmnixSqliteResult> decodeSqliteQuery(String payload) async {
  if (payload.length > _backgroundThreshold) {
    return Isolate.run(() => _decodeQuery(payload));
  }
  return _decodeQuery(payload);
}

OmnixSqliteResult _decodeQuery(String payload) =>
    OmnixSqliteResult.fromJson(jsonDecode(payload) as Map<String, dynamic>);

Future<List<OmnixSqliteResult>> decodeSqliteBatch(String payload) async {
  if (payload.length > _backgroundThreshold) {
    return Isolate.run(() => _decodeBatch(payload));
  }
  return _decodeBatch(payload);
}

List<OmnixSqliteResult> _decodeBatch(String payload) => List.unmodifiable(
  (jsonDecode(payload) as List).map(
    (r) => OmnixSqliteResult.fromJson(r as Map<String, dynamic>),
  ),
);
