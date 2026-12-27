//! Bounded event burst buffering, separate from task acceptance and execution.
//! Hosts persist this state with job admission before dispatching any executor.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BurstPolicy {
    pub debounce_ms: u64,
    pub max_delay_ms: u64,
    pub max_events: usize,
}
impl Default for BurstPolicy {
    fn default() -> Self {
        Self {
            debounce_ms: 5000,
            max_delay_ms: 30000,
            max_events: 12,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceEvent {
    pub id: String,
    pub source: String,
    pub kind: String,
    pub subject: String,
    pub observed_ms: u64,
    pub metadata: BTreeMap<String, Value>,
    pub payload: Value,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Burst {
    policy: BurstPolicy,
    first_ms: u64,
    due_ms: u64,
    events: Vec<SourceEvent>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Seen {
    source: String,
    id: String,
    fingerprint: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BurstQueue {
    version: u32,
    pending: Vec<Burst>,
    seen: Vec<Seen>,
}
impl Default for BurstQueue {
    fn default() -> Self {
        Self {
            version: 1,
            pending: vec![],
            seen: vec![],
        }
    }
}
fn text(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && !s.contains('\0')
}
fn valid_policy(p: &BurstPolicy) -> bool {
    (1..=20).contains(&p.max_events)
        && p.debounce_ms <= p.max_delay_ms
        && (1..=3600000).contains(&p.max_delay_ms)
}
fn valid_event(e: &SourceEvent) -> bool {
    text(&e.id, 40)
        && e.id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && text(&e.source, 80)
        && text(&e.kind, 80)
        && text(&e.subject, 512)
        && e.metadata.len() <= 16
        && e.metadata.iter().all(|(k, v)| {
            text(k, 80)
                && !v.is_array()
                && !v.is_object()
                && v.as_str().is_none_or(|s| s.len() <= 1024)
        })
        && e.payload.to_string().len() <= 8192
}
fn canonical(v: &Value) -> Value {
    match v {
        Value::Object(map) => Value::Object(
            map.iter()
                .collect::<BTreeMap<_, _>>()
                .into_iter()
                .map(|(k, v)| (k.clone(), canonical(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
        _ => v.clone(),
    }
}
impl BurstQueue {
    pub fn decode(value: Value) -> Result<Self, String> {
        let q: Self = serde_json::from_value(value).map_err(|_| "Invalid burst buffer")?;
        if q.version != 1
            || q.pending.len() > 32
            || q.seen.len() > 256
            || q.snapshot()?.to_string().len() > 393216
            || q.pending.iter().any(|b| {
                !valid_policy(&b.policy)
                    || b.events.is_empty()
                    || b.events.len() > b.policy.max_events
                    || b.events.iter().any(|e| !valid_event(e))
                    || b.due_ms < b.first_ms
                    || b.due_ms > b.first_ms.saturating_add(b.policy.max_delay_ms)
            })
        {
            return Err("Invalid burst buffer bounds".into());
        }
        Ok(q)
    }
    pub fn snapshot(&self) -> Result<Value, String> {
        serde_json::to_value(self).map_err(|_| "Burst encoding failed".into())
    }
    /// Deduplicate exact redelivery. Updates replace the same subject in a pending burst.
    /// A false result is a duplicate/stale event, never evidence of task execution.
    pub fn push(
        &mut self,
        event: SourceEvent,
        policy: BurstPolicy,
        now: u64,
    ) -> Result<bool, String> {
        let mut candidate = self.clone();
        let accepted = candidate.push_inner(event, policy, now)?;
        if candidate.snapshot()?.to_string().len() > 393216 {
            return Err("Burst buffer byte budget exceeded; event not accepted".into());
        }
        *self = candidate;
        Ok(accepted)
    }
    fn push_inner(
        &mut self,
        event: SourceEvent,
        policy: BurstPolicy,
        now: u64,
    ) -> Result<bool, String> {
        if !valid_event(&event)
            || !valid_policy(&policy)
            || event.observed_ms > now
            || now - event.observed_ms > 86400000
        {
            return Err("Invalid or expired source event".into());
        }
        let fingerprint = format!(
            "{:x}",
            Sha256::digest(
                canonical(&serde_json::to_value(&event).map_err(|_| "Invalid event")?)
                    .to_string()
                    .as_bytes()
            )
        );
        if let Some(seen) = self
            .seen
            .iter()
            .find(|s| s.source == event.source && s.id == event.id)
        {
            return if seen.fingerprint == fingerprint {
                Ok(false)
            } else {
                Err("Event identity reused with different content".into())
            };
        }
        if self.pending.iter().flat_map(|b| &b.events).any(|e| {
            e.source == event.source
                && e.kind == event.kind
                && e.metadata == event.metadata
                && e.subject == event.subject
                && e.observed_ms > event.observed_ms
        }) {
            return Ok(false);
        }
        if let Some(pending) = self
            .pending
            .iter()
            .flat_map(|b| &b.events)
            .find(|e| e.source == event.source && e.id == event.id)
        {
            return if canonical(&serde_json::to_value(pending).map_err(|_| "Invalid event")?)
                == canonical(&serde_json::to_value(&event).map_err(|_| "Invalid event")?)
            {
                Ok(false)
            } else {
                Err("Event identity reused with different content".into())
            };
        }
        let mut selected = None;
        for (index, burst) in self.pending.iter().enumerate() {
            let first = &burst.events[0];
            if first.source != event.source
                || first.kind != event.kind
                || first.metadata != event.metadata
            {
                continue;
            }
            if burst
                .events
                .iter()
                .any(|e| e.subject == event.subject && e.observed_ms > event.observed_ms)
            {
                return Ok(false);
            }
            let mut candidate = burst.events.clone();
            candidate.retain(|e| e.subject != event.subject);
            candidate.push(event.clone());
            if candidate.len() <= burst.policy.max_events
                && serde_json::to_vec(&candidate)
                    .map_err(|_| "Invalid event")?
                    .len()
                    <= 32768
            {
                selected = Some((index, candidate));
                break;
            }
        }
        if let Some((index, events)) = selected {
            let b = &mut self.pending[index];
            b.events = events;
            b.due_ms = now
                .saturating_add(b.policy.debounce_ms)
                .min(b.first_ms.saturating_add(b.policy.max_delay_ms));
        } else {
            if self.pending.len() >= 32 {
                return Err("Burst buffer full; event not accepted".into());
            }
            self.pending.push(Burst {
                due_ms: now.saturating_add(policy.debounce_ms),
                policy,
                first_ms: now,
                events: vec![event.clone()],
            });
        }
        self.seen.push(Seen {
            source: event.source,
            id: event.id,
            fingerprint,
        });
        if self.seen.len() > 256 {
            self.seen.remove(0);
        }
        Ok(true)
    }
    /// Returns a bounded number of due aggregate events; admission and persistence
    /// must commit with this removal before an executor may run.
    pub fn drain_due(&mut self, now: u64, limit: usize) -> Result<Vec<Value>, String> {
        if !(1..=8).contains(&limit) {
            return Err("Invalid burst drain limit".into());
        }
        self.pending
            .retain(|b| now.saturating_sub(b.first_ms) <= 86400000);
        self.pending.sort_by_key(|b| b.due_ms);
        let count = self
            .pending
            .iter()
            .take(limit)
            .take_while(|b| b.due_ms <= now)
            .count();
        Ok(self.pending.drain(..count).map(|b| {
            let first=&b.events[0];
            json!({"id":first.id,"source":first.source,"kind":first.kind,"metadata":first.metadata,
                "payload":{"events":b.events.iter().map(|e|json!({"id":e.id,"subject":e.subject,"observed_ms":e.observed_ms,"payload":e.payload})).collect::<Vec<_>>()}})
        }).collect())
    }
    pub fn next_due_ms(&self) -> Option<u64> {
        self.pending.iter().map(|b| b.due_ms).min()
    }
    pub fn discard_source(&mut self, source: &str) {
        self.pending.retain(|b| b.events[0].source != source);
        self.seen.retain(|e| e.source != source);
    }
}
#[cfg(test)]
mod tests;
