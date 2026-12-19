import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:omnix_storage/omnix_storage.dart';
import 'package:test/test.dart';

final class _Transport implements OmnixSqliteTransport {
  int opens = 0;
  int closes = 0;
  final requests = <Map<String, Object?>>[];
  Completer<void>? gate;
  bool fail = false;

  @override
  Future<BigInt> open(String path) async {
    opens++;
    return BigInt.one;
  }

  @override
  Future<String> request(BigInt id, String operation, String payload) async {
    requests.add({'operation': operation, 'payload': jsonDecode(payload)});
    await gate?.future;
    if (fail) throw StateError('Simulated SQLite failure');
    const result = {
      'columns': <String>[],
      'rows': <List<Object?>>[],
      'changed': 1,
    };
    return jsonEncode(
      operation == 'query'
          ? result
          : [for (final _ in jsonDecode(payload) as List) result],
    );
  }

  @override
  Future<void> close(BigInt id) async {
    closes++;
  }
}

void main() {
  test(
    'lazy queries use positional parameters, preserving 64-bit integers and blobs',
    () async {
      final transport = _Transport();
      final store = OmnixSqliteDatabase(
        path: 'unused.sqlite',
        transport: transport,
      );
      final bytes = Uint8List.fromList([0, 128, 255]);
      final query = store.query(
        'SELECT ?1, ?2',
        parameters: [9223372036854775807, bytes],
      );
      bytes[0] = 20;
      await query;
      expect(transport.opens, 1);
      expect(transport.requests.single['operation'], 'query');
      final payload = transport.requests.single['payload'] as Map;
      expect(payload['parameters'], [
        {'type': 'integer', 'value': '9223372036854775807'},
        {'type': 'blob', 'value': 'AID/'},
      ]);
      await store.close();
    },
  );

  test(
    'batch is one bridge request and failed requests do not poison the queue',
    () async {
      final transport = _Transport()..fail = true;
      final store = OmnixSqliteDatabase(
        path: 'unused.sqlite',
        transport: transport,
      );
      await expectLater(
        store.batch([const OmnixSqliteStatement('CREATE TABLE data(id)')]),
        throwsStateError,
      );
      transport.fail = false;
      final results = await store.batch([
        const OmnixSqliteStatement(
          'INSERT INTO data VALUES(?1)',
          parameters: [1],
        ),
        const OmnixSqliteStatement('SELECT * FROM data', query: true),
      ]);
      expect(results, hasLength(2));
      expect(results.first.changed, 1);
      expect(transport.requests, hasLength(2));
      expect(transport.requests.last['payload'] as List, hasLength(2));
      expect(transport.opens, 1);
      await store.close();
    },
  );

  test(
    'close drains accepted operations, rejects new work and closes only once',
    () async {
      final transport = _Transport()..gate = Completer<void>();
      final store = OmnixSqliteDatabase(
        path: 'unused.sqlite',
        transport: transport,
      );
      final query = store.query('SELECT 1');
      final closing = store.close();
      expect(store.close(), same(closing));
      await expectLater(store.query('SELECT 2'), throwsStateError);
      expect(transport.closes, 0);
      transport.gate!.complete();
      await query;
      await closing;
      expect(transport.closes, 1);
    },
  );

  test('typed result decoding preserves duplicate column names and media', () {
    final result = OmnixSqliteResult.fromJson({
      'columns': ['same', 'same', 'media', 'text', 'real', 'missing'],
      'rows': [
        [
          {'type': 'integer', 'value': '-9223372036854775808'},
          {'type': 'integer', 'value': '9223372036854775807'},
          {
            'type': 'blob',
            'value': [0, 128, 255],
          },
          {'type': 'text', 'value': 'hello'},
          {'type': 'real', 'value': 1.25},
          {'type': 'null'},
        ],
      ],
      'changed': 0,
    });
    expect(result.columns.take(2), ['same', 'same']);
    expect(result.rows.single, [
      -9223372036854775808,
      9223372036854775807,
      Uint8List.fromList([0, 128, 255]),
      'hello',
      1.25,
      null,
    ]);
    expect(() => result.rows.clear(), throwsUnsupportedError);
    expect(() => result.rows.single.clear(), throwsUnsupportedError);
  });

  test('unsupported parameters fail before reaching native storage', () async {
    final transport = _Transport();
    final store = OmnixSqliteDatabase(
      path: 'unused.sqlite',
      transport: transport,
    );
    for (final value in [
      true,
      DateTime(2026),
      double.infinity,
      BigInt.one << 63,
    ]) {
      expect(
        () => store.query('SELECT ?1', parameters: [value]),
        throwsArgumentError,
      );
    }
    expect(transport.opens, 0);
    await store.close();
    expect(transport.closes, 0);
  });
}
