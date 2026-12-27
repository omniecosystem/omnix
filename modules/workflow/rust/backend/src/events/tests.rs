use super::*;
fn event(id: &str, subject: &str, time: u64) -> SourceEvent {
    SourceEvent {
        id: id.into(),
        source: "notifications".into(),
        kind: "arrival".into(),
        subject: subject.into(),
        observed_ms: time,
        metadata: BTreeMap::from([("app".into(), json!("sample"))]),
        payload: json!({"body":id}),
    }
}
#[test]
fn redelivery_and_identity_conflicts_survive_reopen() {
    let mut q = BurstQueue::default();
    let e = event("one", "thread", 100);
    assert!(q.push(e.clone(), Default::default(), 100).unwrap());
    let mut q = BurstQueue::decode(q.snapshot().unwrap()).unwrap();
    assert!(!q.push(e.clone(), Default::default(), 101).unwrap());
    let mut changed = e;
    changed.payload = json!("changed");
    assert!(q.push(changed, Default::default(), 101).is_err());
    assert!(q.drain_due(5099, 1).unwrap().is_empty());
    assert_eq!(q.drain_due(5100, 1).unwrap().len(), 1);
}
#[test]
fn subject_updates_replace_pending_context_without_regressing() {
    let mut q = BurstQueue::default();
    q.push(event("one", "thread", 100), Default::default(), 100)
        .unwrap();
    q.push(event("two", "thread", 200), Default::default(), 200)
        .unwrap();
    assert!(!q
        .push(event("older", "thread", 150), Default::default(), 201)
        .unwrap());
    let batch = q.drain_due(5200, 1).unwrap();
    assert_eq!(batch[0]["payload"]["events"].as_array().unwrap().len(), 1);
    assert_eq!(batch[0]["payload"]["events"][0]["id"], "two");
}
#[test]
fn sustained_arrivals_cannot_postpone_past_maximum_delay() {
    let mut q = BurstQueue::default();
    let p = BurstPolicy {
        debounce_ms: 10,
        max_delay_ms: 25,
        max_events: 12,
    };
    for n in 0..5 {
        q.push(event(&format!("e{n}"), "thread", n * 6), p.clone(), n * 6)
            .unwrap();
    }
    assert_eq!(q.next_due_ms(), Some(25));
    assert_eq!(q.drain_due(25, 1).unwrap().len(), 1);
}
#[test]
fn app_scopes_and_sources_are_separate_and_can_be_discarded() {
    let mut q = BurstQueue::default();
    q.push(event("one", "a", 0), Default::default(), 0).unwrap();
    let mut e = event("two", "b", 0);
    e.metadata.insert("app".into(), json!("other"));
    q.push(e, Default::default(), 0).unwrap();
    let mut e = event("three", "c", 0);
    e.source = "desktop".into();
    q.push(e, Default::default(), 0).unwrap();
    q.discard_source("notifications");
    assert_eq!(q.drain_due(5000, 8).unwrap().len(), 1);
}
#[test]
fn full_queue_rejects_without_consuming_event_identity() {
    let mut q = BurstQueue::default();
    let p = BurstPolicy {
        max_events: 1,
        ..Default::default()
    };
    for n in 0..32 {
        q.push(event(&format!("e{n}"), &format!("s{n}"), 0), p.clone(), 0)
            .unwrap();
    }
    let e = event("overflow", "extra", 0);
    let before = q.snapshot().unwrap();
    assert!(q.push(e.clone(), p.clone(), 0).is_err());
    assert_eq!(q.snapshot().unwrap(), before);
    q.drain_due(5000, 1).unwrap();
    assert!(q.push(e, p, 5000).unwrap());
}
#[test]
fn expired_context_is_not_admitted() {
    let mut q = BurstQueue::default();
    q.push(event("one", "a", 0), Default::default(), 0).unwrap();
    assert!(q.drain_due(86400001, 1).unwrap().is_empty());
    assert!(q.next_due_ms().is_none());
    assert!(q
        .push(event("old", "a", 0), Default::default(), 86400001)
        .is_err());
}
#[test]
fn invalid_policy_and_payload_are_rejected_without_mutation() {
    let mut q = BurstQueue::default();
    let before = q.snapshot().unwrap();
    assert!(q
        .push(
            event("one", "a", 0),
            BurstPolicy {
                max_events: 0,
                ..Default::default()
            },
            0
        )
        .is_err());
    let mut e = event("one", "a", 0);
    e.payload = json!("x".repeat(8193));
    assert!(q.push(e, Default::default(), 0).is_err());
    assert_eq!(q.snapshot().unwrap(), before);
    assert!(q.drain_due(0, 0).is_err());
    assert!(BurstQueue::decode(json!({"version":99,"pending":[],"seen":[]})).is_err());
}

#[test]
fn byte_budget_rejection_is_transactional() {
    let mut q = BurstQueue::default();
    let mut refused = None;
    for n in 0..640 {
        let mut e = event(&format!("e{n}"), &format!("s{n}"), 0);
        e.payload = json!("x".repeat(8000));
        let before = q.snapshot().unwrap();
        if q.push(e, Default::default(), 0).is_err() {
            refused = Some(n);
            assert_eq!(q.snapshot().unwrap(), before);
            break;
        }
    }
    assert!(refused.is_some());
    assert!(q.snapshot().unwrap().to_string().len() <= 393216);
}
#[test]
fn pending_identity_is_protected_after_recent_dedup_window_rolls() {
    let mut q = BurstQueue::default();
    q.push(event("retained", "first", 0), Default::default(), 0)
        .unwrap();
    for n in 0..260 {
        q.push(
            event(&format!("e{n}"), "changing", n),
            Default::default(),
            n,
        )
        .unwrap();
    }
    let mut changed = event("retained", "first", 0);
    changed.payload = json!("different");
    assert!(q.push(changed, Default::default(), 260).is_err());
}
