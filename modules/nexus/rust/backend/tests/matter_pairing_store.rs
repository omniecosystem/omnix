// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
#![cfg(feature = "matter-pairing-sqlite")]
use omnix_nexus::matter::pairing_store::PairingStore;

fn scope() -> String {
    "a".repeat(64)
}

#[test]
fn preserves_existing_host_tables_and_schema_version() {
    use omnix_storage::RelationalStore;
    use serde_json::{json, Value};
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("host.sqlite");
    let mut host = RelationalStore::open(&path).unwrap();
    host.request(
        "batch",
        &json!([
            {"sql":"CREATE TABLE existing_records(value TEXT)"},
            {"sql":"INSERT INTO existing_records VALUES('preserved')"},
            {"sql":"PRAGMA user_version=77"}
        ])
        .to_string(),
    )
    .unwrap();
    let mut store = PairingStore::open(&path, &scope()).unwrap();
    let attempt = store.begin("1").unwrap();
    store.verified(attempt, "1", true, true).unwrap();
    drop(store);
    for (sql, expected) in [
        ("SELECT value FROM existing_records", "preserved"),
        ("PRAGMA user_version", "77"),
    ] {
        let result: Value = serde_json::from_str(
            &host
                .request("query", &json!({"sql":sql,"query":true}).to_string())
                .unwrap(),
        )
        .unwrap();
        assert_eq!(result["rows"][0][0]["value"], expected);
    }
}

#[test]
fn catalogue_limit_does_not_silently_truncate_or_leave_an_extra_pending_node() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("catalogue.sqlite");
    let mut store = PairingStore::open(&path, &scope()).unwrap();
    for id in 1..=128 {
        let node = id.to_string();
        let attempt = store.begin(&node).unwrap();
        store.verified(attempt, &node, true, true).unwrap();
    }
    assert_eq!(store.paired_nodes().unwrap().len(), 128);
    assert!(store.begin("129").is_err());
    assert_eq!(store.state("129").unwrap(), None);
    store.revoke("1").unwrap();
    let next = store.begin("129").unwrap();
    store.failed(next, "129").unwrap();
    assert_eq!(store.paired_nodes().unwrap().len(), 127);
}

#[test]
fn verifies_only_after_both_successes_and_reopens_durably() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("catalogue.sqlite");
    let mut store = PairingStore::open(&path, &scope()).unwrap();
    let attempt = store.begin("18446744004990074879").unwrap();
    assert!(store.paired_nodes().unwrap().is_empty());
    for (attested, completed) in [(false, false), (true, false), (false, true)] {
        assert!(store
            .verified(attempt, "18446744004990074879", attested, completed)
            .is_err());
        assert!(store.paired_nodes().unwrap().is_empty());
    }
    store
        .verified(attempt, "18446744004990074879", true, true)
        .unwrap();
    assert_eq!(store.paired_nodes().unwrap(), vec![0xFFFF_FFEF_FFFF_FFFF]);
    drop(store);
    let mut store = PairingStore::open(&path, &scope()).unwrap();
    assert_eq!(store.paired_nodes().unwrap(), vec![0xFFFF_FFEF_FFFF_FFFF]);
    store.revoke("18446744004990074879").unwrap();
    assert!(store.paired_nodes().unwrap().is_empty());
    assert_eq!(
        store.state("18446744004990074879").unwrap().as_deref(),
        Some("revoked")
    );
    assert!(store.begin("18446744004990074879").is_err());
}

#[test]
fn interrupted_attempts_are_quarantined_and_late_callbacks_cannot_activate_them() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("catalogue.sqlite");
    let mut store = PairingStore::open(&path, &scope()).unwrap();
    let old = store.begin("123").unwrap();
    assert!(PairingStore::open(&path, &scope()).is_err());
    assert!(store.begin("124").is_err());
    assert_eq!(store.state("123").unwrap().as_deref(), Some("pending"));
    drop(store);
    let mut store = PairingStore::open(&path, &scope()).unwrap();
    assert_eq!(store.state("123").unwrap().as_deref(), Some("uncertain"));
    assert!(store.verified(old, "123", true, true).is_err());
    assert!(store.begin("123").is_err());
    assert!(store.paired_nodes().unwrap().is_empty());
    let new = store.begin("124").unwrap();
    assert!(store.verified(old, "124", true, true).is_err());
    store.failed(new, "124").unwrap();
    assert!(store.verified(new, "124", true, true).is_err());
}

#[test]
fn fabric_scopes_never_share_authorization_and_invalid_ids_fail() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("catalogue.sqlite");
    assert!(PairingStore::open(&path, "name").is_err());
    let mut first = PairingStore::open(&path, &scope()).unwrap();
    for invalid in ["0", "01", "-1", "18446744073709551615"] {
        assert!(first.begin(invalid).is_err());
    }
    let attempt = first.begin("123").unwrap();
    first.verified(attempt, "123", true, true).unwrap();
    drop(first);
    let mut second = PairingStore::open(&path, &"b".repeat(64)).unwrap();
    assert!(second.paired_nodes().unwrap().is_empty());
    assert!(second.verified(attempt, "123", true, true).is_err());
    let attempt = second.begin("123").unwrap();
    second.failed(attempt, "123").unwrap();
    drop(second);
    let mut first = PairingStore::open(&path, &scope()).unwrap();
    assert_eq!(first.paired_nodes().unwrap(), vec![123]);
}
