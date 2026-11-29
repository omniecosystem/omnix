import 'dart:convert';
import 'dart:typed_data';

import 'package:omnix_storage/src/sqlite_codec.dart';
import 'package:omnix_storage/omnix_storage.dart';
import 'package:test/test.dart';

void main() {
  test(
    'large media encoding snapshots mutable input before background work',
    () async {
      final bytes = Uint8List.fromList(
        List.generate(256 * 1024, (i) => i % 256),
      );
      final commands = snapshotSqliteCommands([
        OmnixSqliteStatement('SELECT ?1', parameters: [bytes], query: true),
      ]);
      final payload = encodeSqliteCommands(commands, batch: false);
      bytes.fillRange(0, bytes.length, 0);
      final data = jsonDecode(await payload) as Map;
      final restored = base64Decode(
        (data['parameters'] as List).single['value'] as String,
      );
      expect(restored.length, 256 * 1024);
      expect(restored[255], 255);
      expect(restored.last, 255);
    },
  );

  test(
    'large query and batch results decode media without losing types',
    () async {
      final bytes = Uint8List.fromList(
        List.generate(256 * 1024, (i) => i % 256),
      );
      final result = {
        'columns': ['media', 'large_integer'],
        'rows': [
          [
            {'type': 'blob', 'value': base64Encode(bytes)},
            {'type': 'integer', 'value': '9223372036854775807'},
          ],
        ],
        'changed': 0,
      };
      final query = await decodeSqliteQuery(jsonEncode(result));
      final batch = await decodeSqliteBatch(jsonEncode([result]));
      expect(query.rows.single.first, bytes);
      expect(batch.single.rows.single.first, bytes);
      expect(query.rows.single.last, 9223372036854775807);
    },
  );
}
