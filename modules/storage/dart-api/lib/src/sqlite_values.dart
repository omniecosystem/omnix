import 'dart:typed_data';
import 'dart:convert';

Map<String, Object?> encodeSqliteValue(Object? value) {
  if (value == null) return {'type': 'null'};
  if (value is int || value is BigInt) {
    final integer = BigInt.parse(value.toString());
    if (integer < -(BigInt.one << 63) || integer >= BigInt.one << 63) {
      throw ArgumentError.value(
        value,
        'value',
        'Outside SQLite integer range.',
      );
    }
    return {'type': 'integer', 'value': value.toString()};
  }
  if (value is double && value.isFinite) {
    return {'type': 'real', 'value': value};
  }
  if (value is String) return {'type': 'text', 'value': value};
  if (value is Uint8List) return {'type': 'blob', 'value': base64Encode(value)};
  throw ArgumentError.value(value, 'value', 'Unsupported SQLite parameter.');
}

Object? decodeSqliteValue(Object? encoded) {
  if (encoded is! Map<String, dynamic>) {
    throw const FormatException('Invalid SQLite result value.');
  }
  final type = encoded['type'];
  final value = encoded['value'];
  if (type == 'null' && value == null) return null;
  if (type == 'integer' && value is String) return int.parse(value);
  if (type == 'real' && value is num && value.isFinite) return value.toDouble();
  if (type == 'text' && value is String) return value;
  if (type == 'blob' && value is String) return base64Decode(value);
  if (type == 'blob' &&
      value is List &&
      value.every((byte) => byte is int && byte >= 0 && byte <= 255)) {
    return Uint8List.fromList(value.cast<int>());
  }
  throw const FormatException('Unsupported SQLite result value.');
}
