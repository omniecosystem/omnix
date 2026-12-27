import 'dart:io';
import 'dart:typed_data';

import 'package:omnix_storage/omnix_storage.dart';
import 'package:test/test.dart';

import '../../../../dart-api/test/native_test_support.dart';
import 'ffi_transport.dart';

void main() {
  for (final name in ['FRB', 'FFI']) {
    group(name, () {
      late Directory dir;
      late OmnixSqliteDatabase db;
      final transport = name == 'FRB'
          ? null
          : FfiTransport(Platform.environment['STORAGE_DLL']!);
      OmnixSqliteDatabase connect(String path) =>
          OmnixSqliteDatabase(path: path, transport: transport);
      setUp(() async {
        if (transport == null) await loadTestBridge();
        dir = Directory.systemTemp.createTempSync('storage-parity-');
        addTearDown(() => dir.deleteSync(recursive: true));
        db = connect(dir.uri.resolve('app.db').toFilePath());
        addTearDown(db.close);
      });

      test(
        'parameterized writes, rollback, consistent backup and reopen',
        () async {
          const create = OmnixSqliteStatement(
            'CREATE TABLE notes(body TEXT UNIQUE)',
          );
          const insert = OmnixSqliteStatement(
            'INSERT INTO notes VALUES (?)',
            parameters: ["it's local"],
          );
          await db.batch([create]);
          await expectLater(db.batch([insert, insert]), throwsA(anything));
          expect((await db.query('SELECT * FROM notes')).rows, isEmpty);
          final results = await db.batch([
            insert,
            const OmnixSqliteStatement('SELECT body FROM notes', query: true),
          ]);
          expect(results.first.changed, 1);
          expect(results.last.rows.single, insert.parameters);
          final path = dir.uri.resolve('copy.db').toFilePath();
          await db.backup(path);
          await db.close();
          final copy = connect(path);
          addTearDown(copy.close);
          expect(
            (await copy.query(
              'SELECT body FROM notes WHERE body = ?',
              parameters: insert.parameters,
            )).rows.single,
            insert.parameters,
          );
        },
      );

      test('all SQLite types, argument snapshot and row limits', () async {
        final bytes = Uint8List.fromList([0, 255, 7]);
        final args = [
          null,
          9223372036854775807,
          -9223372036854775808,
          2.5,
          'éwé ∞',
          bytes,
        ];
        final result = db.query('SELECT ?,?,?,?,?,?', parameters: args);
        bytes[0] = 9;
        expect((await result).rows.single, [
          ...args.take(5),
          [0, 255, 7],
        ]);
        await expectLater(
          db.query('SELECT 1 UNION ALL SELECT 2', rowLimit: 1),
          throwsA(anything),
        );
        await expectLater(
          db.query('CREATE TABLE forbidden(x)'),
          throwsA(anything),
        );
        expect((await db.query('SELECT 1')).rows.single.single, 1);
      });
    });
  }
}
