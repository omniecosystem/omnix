// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:omnix_storage/omnix_storage.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets(
    'SQLite migrates, rolls back and persists on ${Platform.operatingSystem}',
    (tester) async {
      await tester.runAsync(() async {
        final folder = await Directory.systemTemp.createTemp('omnix-storage-');
        addTearDown(() => folder.delete(recursive: true));
        final file = File.fromUri(folder.uri.resolve('storage.db'));
        final db = OmnixSqliteDatabase(path: file.path);
        const insert = OmnixSqliteStatement(
          'INSERT INTO notes(id, body) VALUES (?, ?)',
          parameters: [1, "Lomé's 🌍"],
        );
        try {
          await db.batch(const [
            OmnixSqliteStatement('CREATE TABLE notes(id INTEGER PRIMARY KEY)'),
            OmnixSqliteStatement('ALTER TABLE notes ADD COLUMN body TEXT'),
            OmnixSqliteStatement('PRAGMA user_version = 2'),
            insert,
          ]);
          await expectLater(
            db.batch(const [
              OmnixSqliteStatement("UPDATE notes SET body = 'rollback'"),
              insert,
            ]),
            throwsA(anything),
          );
          expect(
            (await db.query('SELECT body FROM notes')).rows.single.single,
            insert.parameters.last,
          );
          await db.batch(const [
            OmnixSqliteStatement(
              'UPDATE notes SET body = ? WHERE id = 1',
              parameters: ['saved'],
            ),
          ]);
        } finally {
          await db.close();
        }
        expect(await file.length(), greaterThan(0));
        final reopened = OmnixSqliteDatabase(path: file.path);
        try {
          expect(
            (await reopened.query('PRAGMA user_version')).rows.single.single,
            2,
          );
          expect(
            (await reopened.query('SELECT body FROM notes')).rows.single.single,
            'saved',
          );
          await reopened.batch(const [
            OmnixSqliteStatement('DELETE FROM notes'),
          ]);
          expect((await reopened.query('SELECT * FROM notes')).rows, isEmpty);
          expect(
            (await reopened.query('PRAGMA integrity_check')).rows.single.single,
            'ok',
          );
        } finally {
          await reopened.close();
        }
      });
    },
  );
}
