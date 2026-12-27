// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';
import 'package:omnix_storage/omnix_storage.dart';

Future<void> main() async {
  final dir = await Directory.systemTemp.createTemp('consumer-');
  final path = dir.uri.resolve('demo.db').toFilePath();
  final db = OmnixSqliteDatabase(path: path);
  const insert = OmnixSqliteStatement(
    'INSERT INTO notes VALUES (?)',
    parameters: ['Ewé ∞'],
  );
  try {
    await db.batch([
      const OmnixSqliteStatement('CREATE TABLE notes(body TEXT UNIQUE)'),
    ]);
    try {
      await db.batch([insert, insert]);
      throw StateError('expected duplicate error');
    } on SqliteFailure catch (e) {
      if (e.code != -4) rethrow;
    }
    if ((await db.query('SELECT * FROM notes')).rows.isNotEmpty)
      throw StateError('rollback');
    await db.batch([insert]);
    await db.close();
    final reopened = OmnixSqliteDatabase(path: path);
    try {
      if ((await reopened.query('SELECT body FROM notes')).rows.single.single !=
          insert.parameters.single)
        throw StateError('reopen');
    } finally {
      await reopened.close();
    }
  } finally {
    await db.close();
    await dir.delete(recursive: true);
  }
  print('PASS SQLite rollback and Unicode reopen');
}
