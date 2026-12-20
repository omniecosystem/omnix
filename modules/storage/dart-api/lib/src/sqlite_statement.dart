import 'sqlite_values.dart';

/// One trusted host SQL statement with positional parameters.
///
/// Parameters accept `null`, `int`, signed 64-bit `BigInt`, finite `double`,
/// `String` and `Uint8List`. Booleans and dates must be encoded by the host.
/// SQL is not a model-facing capability or an authorization boundary.
final class OmnixSqliteStatement {
  /// Describes a statement without executing it.
  const OmnixSqliteStatement(
    this.sql, {
    this.parameters = const [],
    this.query = false,
    this.rowLimit = 10000,
  });

  final String sql;
  final List<Object?> parameters;
  final bool query;
  final int rowLimit;

  /// Encodes a statement for the native relational protocol.
  Map<String, Object?> toJson() => {
    'sql': sql,
    'parameters': parameters.map(encodeSqliteValue).toList(),
    'query': query,
    'row_limit': rowLimit,
  };
}

/// Ordered result columns and rows, without silently discarding duplicate names.
final class OmnixSqliteResult {
  OmnixSqliteResult._(this.columns, this.rows, this.changed);

  /// Decodes a native query or command result.
  factory OmnixSqliteResult.fromJson(Map<String, dynamic> json) {
    final columns = List<String>.unmodifiable(
      (json['columns'] as List).cast<String>(),
    );
    final rows = List<List<Object?>>.unmodifiable(
      (json['rows'] as List).map((row) {
        final values = List<Object?>.unmodifiable(
          (row as List).map(decodeSqliteValue),
        );
        if (values.length != columns.length) {
          throw const FormatException('SQLite result column count mismatch.');
        }
        return values;
      }),
    );
    return OmnixSqliteResult._(columns, rows, json['changed'] as int);
  }

  final List<String> columns;
  final List<List<Object?>> rows;
  final int changed;
}
