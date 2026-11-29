// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

/// Bounded batching settings for host events awaiting task admission.
///
/// Batching waits for [debounce] after an arrival, at most [maxDelay] after the
/// first arrival. The native buffer validates limits and replaces pending
/// snapshots with the same subject. This policy does not authorize execution.
class OmnixEventBurstPolicy {
  const OmnixEventBurstPolicy({
    this.debounce = const Duration(seconds: 5),
    this.maxDelay = const Duration(seconds: 30),
    this.maxEvents = 12,
  });

  final Duration debounce;
  final Duration maxDelay;
  final int maxEvents;

  Map<String, Object?> toJson() => {
    'debounce_ms': debounce.inMilliseconds,
    'max_delay_ms': maxDelay.inMilliseconds,
    'max_events': maxEvents,
  };
}

/// A host-observed event eligible for an explicitly accepted task trigger.
///
/// [id] and [source] identify an immutable delivery. [subject] identifies the
/// resource whose newer snapshot may replace an older pending snapshot.
/// [metadata] supplies scalar trigger filters. [payload] is evidence rather
/// than task instructions or permission to act.
class OmnixSourceEvent {
  const OmnixSourceEvent({
    required this.id,
    required this.source,
    required this.kind,
    required this.subject,
    required this.observedAt,
    this.metadata = const {},
    required this.payload,
  });

  final String id;
  final String source;
  final String kind;
  final String subject;
  final DateTime observedAt;
  final Map<String, Object?> metadata;
  final Object? payload;

  Map<String, Object?> toJson() => {
    'id': id,
    'source': source,
    'kind': kind,
    'subject': subject,
    'observed_ms': observedAt.millisecondsSinceEpoch,
    'metadata': metadata,
    'payload': payload,
  };
}
