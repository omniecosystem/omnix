import 'dart:convert';
import 'package:test/test.dart';
import 'package:omnix/omnix.dart';

void main() {
  test('event batching uses the existing headless task transport', () async {
    final requests = <Map<String, dynamic>>[];
    final tasks = OmnixEventTasks(
      databasePath: 'tasks.sqlite',
      dispatch: (path, raw) async {
        expect(path, 'tasks.sqlite');
        requests.add(jsonDecode(raw) as Map<String, dynamic>);
        return '{"executionStarted":false}';
      },
    );
    final now = DateTime.fromMillisecondsSinceEpoch(1000, isUtc: true);
    final result = await tasks.bufferEvent(
      event: OmnixSourceEvent(
        id: 'arrival1',
        source: 'notifications',
        kind: 'arrival',
        subject: 'thread1',
        observedAt: now,
        metadata: {'app': 'example'},
        payload: {'body': 'sample'},
      ),
      now: now,
    );
    expect(result['executionStarted'], isFalse);
    expect(requests.single['policy'], {
      'debounce_ms': 5000,
      'max_delay_ms': 30000,
      'max_events': 12,
    });
    expect(requests.single['event']['observed_ms'], 1000);
    expect(requests.single['event']['metadata'], {'app': 'example'});
    await tasks.flushEvents(now: now, limit: 2);
    expect(requests.last, {
      'operation': 'flush_events',
      'now_ms': 1000,
      'limit': 2,
    });
    await tasks.synchronizeSource(source: 'notifications', epoch: 'revision2');
    expect(requests.last, {
      'operation': 'synchronize_source',
      'source': 'notifications',
      'epoch': 'revision2',
    });
    await tasks.discardEvents('notifications');
    expect(requests.last, {
      'operation': 'discard_events',
      'source': 'notifications',
    });
  });
}
