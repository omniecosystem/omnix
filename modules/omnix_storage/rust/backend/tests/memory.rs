#![cfg(feature = "rusqlite")]
use omnix_storage::RelationalStore;
use serde_json::{json, Value};

fn index(db: &mut RelationalStore, action: &str, point: &str) -> Value {
    serde_json::from_str(
        &db.request(
            "memory-index",
            &json!({
                "action":action,"namespace":"test","profile":"test-profile:600-v1",
                "point_id":point,"since":0,"limit":4
            })
            .to_string(),
        )
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn indexing_receipts_survive_restart_and_deleted_sources_leave_cleanup_work() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("memory.sqlite");
    let mut db = RelationalStore::open(&path).unwrap();
    project(&mut db, "a", "thread").unwrap();
    assert_eq!(index(&mut db, "status", "")["has_pending"], true);
    let pending = index(&mut db, "pending", "");
    let point = pending["parts"][0]["point_id"]
        .as_str()
        .unwrap()
        .to_string();
    db.close().unwrap();
    let mut db = RelationalStore::open(&path).unwrap();
    assert_eq!(index(&mut db, "pending", "")["parts"][0]["point_id"], point);
    assert_eq!(index(&mut db, "ack", &point)["accepted"], true);
    assert_eq!(index(&mut db, "status", "")["has_pending"], false);
    assert!(index(&mut db, "pending", "")["parts"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(
        index(&mut db, "validate", &point)["sources"][0]["source_key"],
        "a"
    );
    db.request("memory-delete", r#"{"namespace":"test","source_key":"a"}"#)
        .unwrap();
    assert!(index(&mut db, "validate", &point)["sources"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(index(&mut db, "stale", "")["point_ids"][0], point);
    assert_eq!(index(&mut db, "status", "")["has_stale"], true);
    assert_eq!(index(&mut db, "forget", &point)["forgotten"], true);
    assert_eq!(index(&mut db, "status", "")["has_stale"], false);
}

#[test]
fn deletion_during_embedding_rejects_late_ack_and_preserves_unfinished_cleanup() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = RelationalStore::open(&dir.path().join("memory.sqlite")).unwrap();
    project(&mut db, "a", "thread").unwrap();
    let pending = index(&mut db, "pending", "");
    let point = pending["parts"][0]["point_id"].as_str().unwrap();
    db.request("memory-delete", r#"{"namespace":"test","source_key":"a"}"#)
        .unwrap();
    assert_eq!(index(&mut db, "ack", point)["accepted"], false);
    assert_eq!(index(&mut db, "stale", "")["point_ids"][0], point);
}

#[test]
fn scope_and_profile_do_not_reuse_incompatible_index_receipts() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = RelationalStore::open(&dir.path().join("memory.sqlite")).unwrap();
    project(&mut db, "a", "thread").unwrap();
    let scoped = db
        .request(
            "memory-index",
            &json!({"action":"pending","namespace":"test","profile":"other","sources":[]})
                .to_string(),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&scoped).unwrap()["parts"],
        json!([])
    );
    let pending = index(&mut db, "pending", "");
    let point = pending["parts"][0]["point_id"].as_str().unwrap();
    index(&mut db, "ack", point);
    let other = db
        .request(
            "memory-index",
            &json!({"action":"pending","namespace":"test","profile":"other"}).to_string(),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&other).unwrap()["parts"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(index(&mut db, "forget", point)["forgotten"], false);
}

#[test]
fn unicode_parts_cover_the_complete_source_without_duplicate_acknowledgments() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = RelationalStore::open(&dir.path().join("memory.sqlite")).unwrap();
    project(&mut db, "a", "thread").unwrap();
    // Use the trusted relational API to supply a long source to the generic queue.
    let text = "🌍".repeat(1301);
    db.request("batch",&json!([{"sql":"UPDATE memory_chunks SET text=?1","parameters":[{"type":"text","value":text}]}]).to_string()).unwrap();
    let pending = index(&mut db, "pending", "");
    let parts = pending["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 3);
    assert_eq!(
        parts
            .iter()
            .map(|p| p["text"].as_str().unwrap())
            .collect::<String>(),
        text
    );
    for part in parts {
        index(&mut db, "ack", part["point_id"].as_str().unwrap());
    }
    assert!(index(&mut db, "pending", "")["parts"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn custom_partition_covers_tail_and_policy_cannot_change_inside_profile() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = RelationalStore::open(&dir.path().join("memory.sqlite")).unwrap();
    project(&mut db, "a", "thread").unwrap();
    let text = "\u{1f30d}".repeat(4097);
    db.request("batch",&json!([{"sql":"UPDATE memory_chunks SET text=?1","parameters":[{"type":"text","value":text}]}]).to_string()).unwrap();
    fn custom(
        db: &mut RelationalStore,
        action: &str,
        point: &str,
        size: u32,
    ) -> Result<Value, String> {
        db.request("memory-index",&json!({"action":action,"namespace":"test","profile":"large-v1","part_chars":size,"point_id":point}).to_string())
          .map(|s|serde_json::from_str(&s).unwrap())
    }
    let pending = custom(&mut db, "pending", "", 1536).unwrap();
    let parts = pending["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 3);
    assert_eq!(
        parts
            .iter()
            .map(|p| p["text"].as_str().unwrap())
            .collect::<String>(),
        text
    );
    for p in parts {
        custom(&mut db, "ack", p["point_id"].as_str().unwrap(), 1536).unwrap();
    }
    assert_eq!(
        custom(&mut db, "status", "", 1536).unwrap()["has_pending"],
        false
    );
    assert!(custom(&mut db, "pending", "", 600).is_err());
    assert!(custom(&mut db, "pending", "", 0).is_err());
}
fn project(db: &mut RelationalStore, id: &str, thread: &str) -> Result<String, String> {
    db.request(
        "memory-project",
        &json!({"namespace":"test","source_key":id,"version":"1","observed_at":100,
    "content":format!("evidence {id}"),"nodes":[
      {"id":id,"kind":"observation","label":id},
      {"id":thread,"kind":"conversation","label":thread},
      {"id":"app","kind":"app","label":"app"}],
    "edges":[{"from_id":id,"predicate":"in-conversation","to_id":thread},
      {"from_id":id,"predicate":"originated-from","to_id":"app"}]})
        .to_string(),
    )
}
fn related(db: &mut RelationalStore, seed: &str) -> Value {
    serde_json::from_str(&db.request("memory-neighborhood",&json!({"namespace":"test","seeds":[seed],"predicates":["in-conversation"],"since":0,"depth":2,"limit":8}).to_string()).unwrap()).unwrap()
}
#[test]
fn same_conversation_retrieves_evidence_without_crossing_shared_app() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = RelationalStore::open(&dir.path().join("memory.sqlite")).unwrap();
    project(&mut db, "a", "thread").unwrap();
    project(&mut db, "b", "thread").unwrap();
    project(&mut db, "unrelated", "other-thread").unwrap();
    let result = related(&mut db, "a");
    let keys: Vec<_> = result["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["source_key"].as_str().unwrap())
        .collect();
    assert!(keys.contains(&"a") && keys.contains(&"b"));
    assert!(!keys.contains(&"unrelated"));
}
#[test]
fn replay_is_idempotent_and_deletion_retracts_evidence_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("memory.sqlite");
    let mut db = RelationalStore::open(&path).unwrap();
    project(&mut db, "a", "thread").unwrap();
    project(&mut db, "a", "thread").unwrap();
    project(&mut db, "b", "thread").unwrap();
    assert_eq!(
        related(&mut db, "thread")["sources"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    db.request("memory-delete", r#"{"namespace":"test","source_key":"a"}"#)
        .unwrap();
    db.close().unwrap();
    let mut db = RelationalStore::open(&path).unwrap();
    let result = related(&mut db, "thread");
    assert_eq!(result["sources"].as_array().unwrap().len(), 1);
    assert_eq!(result["sources"][0]["source_key"], "b");
}
#[test]
fn malformed_replacement_rolls_back_original_graph() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = RelationalStore::open(&dir.path().join("memory.sqlite")).unwrap();
    project(&mut db, "a", "thread").unwrap();
    // Reusing an app's identity as a conversation must fail atomically.
    assert!(project(&mut db, "a", "app").is_err());
    assert_eq!(related(&mut db, "thread")["sources"][0]["source_key"], "a");
}
#[test]
fn replacing_source_changes_connections_and_rejects_unbounded_traversal() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = RelationalStore::open(&dir.path().join("memory.sqlite")).unwrap();
    project(&mut db, "a", "old-thread").unwrap();
    project(&mut db, "a", "new-thread").unwrap();
    assert!(related(&mut db, "old-thread")["sources"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(
        related(&mut db, "new-thread")["sources"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(db.request("memory-neighborhood",&json!({"namespace":"test","seeds":["a"],"predicates":["in-conversation"],"since":0,"depth":99,"limit":8}).to_string()).is_err());
}
