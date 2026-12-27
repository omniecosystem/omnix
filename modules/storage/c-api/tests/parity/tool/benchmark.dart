import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;
import 'package:omnix_storage/omnix_storage.dart';
import 'package:omnix_storage/src/rust/frb_generated.dart' show RustLib;

import '../test/ffi_transport.dart';

// Run once per process so each transport starts with an unloaded library.
Future<void> main(List<String> args) async {
  final [mode, library] = args;
  stdout.writeln(jsonEncode(await runBenchmark(mode, library)));
}

Future<Map<String, Object>> runBenchmark(String mode, String library) async {
  final transport = switch (mode) {
    'ffi' => FfiTransport(library),
    'frb' => null,
    _ => throw ArgumentError('Expected ffi or frb'),
  };
  final dir = Directory.systemTemp.createTempSync('omnix-sqlite-bench-');
  final connections = <OmnixSqliteDatabase>[];
  Future<OmnixSqliteDatabase> open() async {
    final path = dir.uri.resolve('bench.db').toFilePath();
    final db = OmnixSqliteDatabase(path: path, transport: transport);
    connections.add(db);
    await db.initialize();
    return db;
  }

  final metrics = <String, Object>{
    'mode': mode,
    'dllBytes': File(library).lengthSync(),
  };
  try {
    metrics['initialRss'] = ProcessInfo.currentRss;
    final startup = Stopwatch()..start();
    if (transport == null) {
      await RustLib.init(externalLibrary: ExternalLibrary.open(library));
    }
    final db = await open();
    verify((await db.query('SELECT 1')).rows.single.single == 1);
    metrics['startupUs'] = startup.elapsedMicroseconds;
    metrics['oneRss'] = ProcessInfo.currentRss;
    for (var i = 1; i < 8; i++) {
      final other = await open();
      verify((await other.query('SELECT 1')).rows.single.single == 1);
    }
    metrics['eightRss'] = ProcessInfo.currentRss;
    for (final other in connections.skip(1)) {
      await other.close();
    }
    await Future<void>.delayed(const Duration(milliseconds: 50));
    await workloads(db, metrics);
  } finally {
    for (final db in connections) {
      await db.close();
    }
    dir.deleteSync(recursive: true);
  }
  metrics['peakRss'] = ProcessInfo.maxRss;
  return metrics;
}

void verify(bool ok) {
  if (!ok) throw StateError('Unexpected SQLite result');
}

Future<void> workloads(
  OmnixSqliteDatabase db,
  Map<String, Object> metrics,
) async {
  Future<void> measure(
    String name,
    int count,
    Future<void> Function() action,
  ) async {
    for (var i = 0; i < 10; i++) {
      await action();
    }
    final samples = <int>[];
    final total = Stopwatch()..start();
    for (var i = 0; i < count; i++) {
      final start = total.elapsedTicks;
      await action();
      samples.add(total.elapsedTicks - start);
    }
    total.stop();
    samples.sort();
    double us(double q) =>
        samples[(q * count).ceil() - 1] * 1e6 / total.frequency;
    metrics[name] = {
      'n': count,
      'p50Us': us(.50),
      'p95Us': us(.95),
      'ops': count * total.frequency / total.elapsedTicks,
    };
  }

  final body = 'Local conversation. ' * 12;
  final bytes = Uint8List(65536)..last = 255;
  await db.batch([
    const OmnixSqliteStatement(
      'CREATE TABLE notes(id INTEGER PRIMARY KEY, body TEXT)',
    ),
    for (var i = 1; i <= 100; i++)
      OmnixSqliteStatement(
        'INSERT INTO notes VALUES (?,?)',
        parameters: [i, body],
      ),
    const OmnixSqliteStatement('CREATE TABLE media(data BLOB)'),
    OmnixSqliteStatement('INSERT INTO media VALUES (?)', parameters: [bytes]),
  ]);
  await measure('lookup', 1000, () async {
    final result = await db.query(
      'SELECT body FROM notes WHERE id=?',
      parameters: [42],
    );
    verify(result.rows.single.single == body);
  });
  await measure('page', 200, () async {
    final rows = (await db.query(
      'SELECT id,body FROM notes ORDER BY id LIMIT 50',
    )).rows;
    verify(
      rows.length == 50 && rows.last.first == 50 && rows.first.last == body,
    );
  });
  await measure('blob', 100, () async {
    final data =
        (await db.query('SELECT data FROM media')).rows.single.single
            as Uint8List;
    verify(data.length == bytes.length && data.last == 255);
  });
  for (final size in [1, 25]) {
    final inserts = List.filled(
      size,
      OmnixSqliteStatement(
        'INSERT INTO notes(body) VALUES (?)',
        parameters: [body],
      ),
    );
    await measure('write$size', 100, () async {
      final results = await db.batch(inserts);
      verify(results.length == size && results.every((r) => r.changed == 1));
    });
  }
  verify(
    (await db.query('SELECT count(*) FROM notes')).rows.single.single ==
        100 + 110 * 26,
  );
}
