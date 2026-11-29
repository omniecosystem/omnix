// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
import 'dart:convert';
import 'infrastructure/rust/rust_initialization.dart';
import 'rust/api/tasks.dart' as native;
import 'agent_extensions.dart';
import 'workflow.dart';
import 'workflow_events.dart';

/// A headless adapter for Rust-owned task admission and durable job lookup.
///
/// The host supplies events and retry contracts. Rust validates proposals,
/// matches accepted triggers, deduplicates events and persists admitted plans.
/// Admission does not execute tools or install an OS event listener or scheduler.
/// Close a job owner before accessing its database through [command].
class OmnixEventTasks {
  OmnixEventTasks({required this.databasePath, this.dispatch});
  final String databasePath;
  final Future<String> Function(String path, String command)? dispatch;

  /// Buffers an event for matching accepted triggers without starting inference.
  ///
  /// Exact redelivery is deduplicated across reopen. Unmatched events are not
  /// buffered. Hosts supply current time and arrange a later [flushEvents] call;
  /// this method neither installs an OS listener nor keeps a model loaded.
  /// Supply [sourceEpoch] after synchronization to reject a changed revision.
  Future<Map<String, dynamic>> bufferEvent({
    required OmnixSourceEvent event,
    required DateTime now,
    String? sourceEpoch,
    OmnixEventBurstPolicy policy = const OmnixEventBurstPolicy(),
  }) => command({
    'operation': 'buffer_event',
    'source_epoch': ?sourceEpoch,
    'event': event.toJson(),
    'now_ms': now.millisecondsSinceEpoch,
    'policy': policy.toJson(),
  });

  /// Admits due batches and removes them in the same durable transaction.
  ///
  /// The response contains pending jobs, not execution receipts. Use [openJob]
  /// with fresh execution grants after releasing the catalogue owner. If any
  /// admission fails, the stored batches remain available for recovery.
  /// A full event inbox returns `status: backpressure` and `EVENT_INBOX_FULL`;
  /// no drained batches commit. Hosts should continue executing accepted jobs
  /// instead of treating this as an inference failure.
  /// Supply both [source] and [sourceEpoch] to require that source revision to
  /// remain current when admission commits.
  Future<Map<String, dynamic>> flushEvents({
    required DateTime now,
    int limit = 1,
    String? source,
    String? sourceEpoch,
  }) => command({
    'operation': 'flush_events',
    'source': ?source,
    'source_epoch': ?sourceEpoch,
    'now_ms': now.millisecondsSinceEpoch,
    'limit': limit,
  });

  /// Synchronizes a host source revision and drops older pending batches.
  ///
  /// Use a new epoch after clearing private source history or changing its scope.
  /// Repeating the same epoch preserves batches across restarts. Existing admitted
  /// jobs remain unchanged and require current source checks before execution.
  Future<Map<String, dynamic>> synchronizeSource({
    required String source,
    required String epoch,
  }) => command({
    'operation': 'synchronize_source',
    'source': source,
    'epoch': epoch,
  });

  /// Discards a source's pending batches and buffered delivery identities.
  ///
  /// Previously admitted jobs are unchanged. Stop accepted triggers separately
  /// when disabling a source, and handle existing jobs according to host policy.
  Future<Map<String, dynamic>> discardEvents(String source) =>
      command({'operation': 'discard_events', 'source': source});

  /// Opens an admitted job with freshly supplied tools and execution grants.
  ///
  /// Rust resumes its durable checkpoint without replaying completed steps.
  /// Opening neither runs nor recovers steps; close the returned owner before
  /// issuing catalogue commands against the same database.
  Future<OmnixWorkflow> openJob({
    required String id,
    required OmnixAgentExtensions extensions,
    BigInt? engineId,
    OmnixWorkflowTransport? transport,
  }) async {
    final job = await command({'operation': 'job', 'id': id});
    final definition = OmnixWorkflowDefinition(
      id: job['id'] as String,
      steps: (job['steps'] as List).map((value) {
        final step = value as Map<String, dynamic>;
        final retry = switch (step['retry']) {
          'SafeToRepeat' => OmnixRetrySafety.safeToRepeat,
          'RequiresReconciliation' => OmnixRetrySafety.requiresReconciliation,
          _ => throw const FormatException('Unknown retry contract.'),
        };
        return OmnixWorkflowStep(
          id: step['id'] as String,
          tool: step['executor'] as String,
          arguments: step['input'] as Map<String, dynamic>,
          retry: retry,
          outputBindings:
              ((step['outputBindings'] as Map<String, dynamic>?) ?? {}).map((
                key,
                value,
              ) {
                final binding = value as Map<String, dynamic>;
                return MapEntry(
                  key,
                  OmnixWorkflowOutputBinding(
                    stepId: binding['step'] as String,
                    pointer: binding['pointer'] as String,
                  ),
                );
              }),
        );
      }).toList(),
    );
    return OmnixWorkflow.open(
      databasePath: databasePath,
      definition: definition,
      extensions: extensions,
      engineId: engineId,
      transport: transport,
    );
  }

  /// Submits a task-catalogue command for native validation and persistence.
  ///
  /// `propose` stores an inactive plan; `accept` enables its future triggers.
  /// `event` and `start` admit jobs without executing them. `stop` disables future
  /// triggers but does not cancel admitted jobs. Use [openJob] to execute or
  /// recover an admitted job with freshly supplied tools and grants.
  ///
  /// Reuse an event's source and ID only for identical redelivery. A manual start
  /// and a source event targeting the same task must use distinct IDs.
  ///
  /// Admission archives fully terminal receipts atomically to free inbox slots.
  /// `list` includes active `events`, the newest `archivedEvents` and an optional
  /// `archiveNextBefore` cursor. Request `history` with that cursor as `before`
  /// for older receipts (newest first, up to 32 per page). `nextBefore` is null
  /// at the end. `archivedSuccessfulEvents` keeps recent successful results
  /// discoverable independently of failed receipts. `archiveSuccessfulNextBefore`
  /// pages that index; `history` also accepts
  /// `successfulOnly: true`. Archived definitions remain available through [openJob], and
  /// identical redelivery is still deduplicated. `inspect` job totals describe
  /// the active inbox; use `history` for archived jobs and results.
  Future<Map<String, dynamic>> command(Map<String, Object?> request) async {
    final encoded = jsonEncode(request);
    final send = dispatch;
    final String raw;
    if (send != null) {
      raw = await send(databasePath, encoded);
    } else {
      await ensureRustInitialized();
      raw = await native.taskCommand(
        databasePath: databasePath,
        commandJson: encoded,
      );
    }
    return jsonDecode(raw) as Map<String, dynamic>;
  }
}
