import 'dart:convert';
import 'dart:io';

import 'package:storage_c_bindings/sqlite_worker.dart';
import 'package:test/test.dart';

void main() {
  final library = Platform.environment['STORAGE_DLL']!;
  late String path;
  setUp(() {
    final dir = Directory.systemTemp.createTempSync('sqlite-ffi-');
    addTearDown(() => dir.deleteSync(recursive: true));
    path = dir.uri.resolve('store.sqlite').toFilePath();
  });
  Matcher failure(int code) =>
      throwsA(isA<SqliteFailure>().having((e) => e.code, 'status', code));
  const query = '{"sql":"SELECT 1 UNION ALL SELECT 2","query":true}';
  test('failed opens and malformed requests return typed errors', () async {
    await expectLater(SqliteWorker.open(library, 'relative'), failure(-2));
    final db = await SqliteWorker.open(library, path);
    addTearDown(db.close);
    await expectLater(db.request('query', '{'), failure(-2));
    await expectLater(db.request('unknown', '{}'), failure(-2));
    expect(jsonDecode(await db.request('memory-init', '{}')), {'schema': 1});
    await expectLater(
      db.request(
        'query',
        '{"query":true,"sql":"SELECT 1 UNION ALL SELECT 2","row_limit":1}',
      ),
      failure(-3),
    );
    await expectLater(
      db.request('batch', '[{"sql":"INVALID SQL"}]'),
      failure(-4),
    );
    await expectLater(db.request('backup', jsonEncode(path)), failure(-5));
    expect(jsonDecode(await db.request('query', query))['rows'], hasLength(2));
  });
  test('drains queued work before closing, reopens read-only', () async {
    final db = await SqliteWorker.open(library, path);
    addTearDown(db.close);
    const create = '[{"sql":"CREATE TABLE t(id INTEGER)"}]';
    final setup = db.request('batch', create);
    final writes = [
      for (var i = 0; i < 20; i++)
        db.request('batch', '[{"sql":"INSERT INTO t VALUES ($i)"}]'),
    ];
    final closing = db.close();
    await expectLater(db.request('query', query), throwsStateError);
    await Future.wait([setup, ...writes]);
    await closing;
    await db.close();
    final reader = await SqliteWorker.open(library, path, readOnly: true);
    addTearDown(reader.close);
    final rows =
        jsonDecode(
              await reader.request(
                'read-batch',
                '[{"query":true,"sql":"SELECT id FROM t ORDER BY rowid"}]',
              ),
            )[0]['rows']
            as List;
    expect(rows.map((r) => r[0]['value']), [for (var i = 0; i < 20; i++) '$i']);
    await expectLater(
      reader.request('batch', '[{"sql":"DELETE FROM t"}]'),
      failure(-4),
    );
  });
}
