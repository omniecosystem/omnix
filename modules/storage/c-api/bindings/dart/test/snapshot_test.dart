import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'package:storage_c_bindings/snapshot_store.dart';
import 'package:test/test.dart';

void main() {
  final library = DynamicLibrary.open(Platform.environment['STORAGE_DLL']!);
  String snapshot(String id, int day) => jsonEncode({
    'schemaVersion': 1,
    'record': {
      'id': id,
      'updatedAt': DateTime.utc(2026, 1, day).toIso8601String(),
    },
    'messages': [
      {'text': 'Ewe \u00e9 \u221e \u{1f310}', 'role': 'user'},
    ],
  });

  test('rejects relative paths and releases native errors', () {
    expect(() => SnapshotStore.open(library, 'relative'), throwsStateError);
  });

  test('round trip, callback ordering, failure recovery and disposal', () {
    final dir = Directory.systemTemp.createTempSync('storage-ffi-');
    addTearDown(() => dir.deleteSync(recursive: true));
    final path = dir.uri.resolve('history.sqlite').toFilePath();
    final store = SnapshotStore.open(library, path);
    addTearDown(store.close);
    expect(store.records(), isEmpty);
    final original = snapshot('chat', 1);
    store.write(original);
    store.write(snapshot('other', 2));
    store.close();
    store.close();
    expect(store.records, throwsStateError);
    final reopened = SnapshotStore.open(library, path);
    addTearDown(reopened.close);
    expect(reopened.read('chat'), original);
    expect(reopened.records().map((row) => jsonDecode(row)['id']), [
      'other',
      'chat',
    ]);
    expect(
      () => reopened.write('{"schemaVersion":2}'),
      throwsA(
        isA<StateError>().having(
          (e) => e.message,
          'native message',
          contains('Unsupported conversation snapshot'),
        ),
      ),
    );
    expect(() => reopened.delete('chat\u0000suffix'), throwsArgumentError);
    expect(reopened.read('chat'), original);
    reopened.delete('chat');
    expect(reopened.read('chat'), isNull);
    expect(reopened.records(), hasLength(1));
  });
}
