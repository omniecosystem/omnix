import 'dart:io';

import 'package:omnix_storage/omnix_storage.dart';
import 'package:path/path.dart' as p;
import 'package:test/test.dart';

import 'native_test_support.dart';

void main() {
  test(
    'native SQLite rolls back and reopens a parameterized backup',
    () async {
      await loadTestBridge();
      final dir = await Directory.systemTemp.createTemp('storage-native-');
      addTearDown(() => dir.delete(recursive: true));
      final db = OmnixSqliteDatabase(path: p.join(dir.path, 'app.db'));
      addTearDown(db.close);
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
      await db.batch([insert]);
      final path = p.join(dir.path, 'copy.db');
      await db.backup(path);
      await db.close();
      final copy = OmnixSqliteDatabase(path: path);
      addTearDown(copy.close);
      final result = await copy.query(
        'SELECT body FROM notes WHERE body = ?',
        parameters: insert.parameters,
      );
      expect(result.rows.single.single, "it's local");
    },
    skip: !Platform.isWindows && !Platform.isLinux && !Platform.isMacOS,
  );
}
