#![cfg(feature = "sqlite")]

use omnix_storage::RelationalStore;
use serde_json::{json, Value};

fn command(sql: &str) -> Value {
    json!({"sql": sql})
}

#[test]
fn read_batches_preserve_order_and_reject_writes_without_changing_data() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = RelationalStore::open(&directory.path().join("read.sqlite")).unwrap();
    store
        .request(
            "batch",
            &json!([
                command("CREATE TABLE data(value TEXT)"),
                command("INSERT INTO data VALUES('saved')")
            ])
            .to_string(),
        )
        .unwrap();
    let read = |sql: &str| json!({"sql":sql,"query":true});
    let rows: Value = serde_json::from_str(
        &store
            .request(
                "read-batch",
                &json!([
                    read("SELECT value FROM data"),
                    read("SELECT count(*) FROM data")
                ])
                .to_string(),
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(rows[0]["rows"][0][0]["value"], "saved");
    assert_eq!(rows[1]["rows"][0][0]["value"], "1");
    for commands in [
        json!([command("DELETE FROM data")]),
        json!([read("INSERT INTO data VALUES('changed') RETURNING value")]),
        json!([
            read("SELECT value FROM data"),
            read("DELETE FROM data RETURNING value")
        ]),
    ] {
        assert!(store.request("read-batch", &commands.to_string()).is_err());
    }
    assert_eq!(
        query(&mut store, "SELECT value FROM data")["rows"][0][0]["value"],
        "saved"
    );
}

#[test]
fn backup_captures_wal_and_never_overwrites_existing_destination() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("wal.sqlite");
    let backup = directory.path().join("backup.sqlite");
    let original = rusqlite::Connection::open(&path).unwrap();
    original.pragma_update(None, "journal_mode", "WAL").unwrap();
    original
        .execute_batch(
            "CREATE TABLE data(value TEXT); INSERT INTO data VALUES('committed WAL data');",
        )
        .unwrap();
    let mut store = RelationalStore::open_read_only(&path).unwrap();
    assert!(store
        .request("batch", &json!([command("DELETE FROM data")]).to_string())
        .is_err());
    let missing = directory.path().join("missing.sqlite");
    assert!(RelationalStore::open_read_only(&missing).is_err());
    assert!(!missing.exists());
    let payload = json!(backup.to_string_lossy()).to_string();
    store.request("backup", &payload).unwrap();
    assert!(store.request("backup", &payload).is_err());
    let mut restored = RelationalStore::open(&backup).unwrap();
    assert_eq!(
        query(&mut restored, "SELECT value FROM data")["rows"][0][0]["value"],
        "committed WAL data"
    );
}
fn query(store: &mut RelationalStore, sql: &str) -> Value {
    serde_json::from_str(
        &store
            .request("query", &json!({"sql":sql,"query":true}).to_string())
            .unwrap(),
    )
    .unwrap()
}

#[test]
fn existing_schema_version_blobs_and_checkpoint_are_preserved() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("existing.sqlite");
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("PRAGMA user_version=12; CREATE TABLE sessions(id TEXT PRIMARY KEY, media BLOB, checkpoint TEXT);").unwrap();
        db.execute(
            "INSERT INTO sessions VALUES (?1,?2,?3)",
            rusqlite::params!["old", vec![0u8, 128, 255], "{\"version\":1}"],
        )
        .unwrap();
    }
    let mut store = RelationalStore::open(&path).unwrap();
    assert_eq!(
        query(&mut store, "PRAGMA user_version")["rows"][0][0]["value"],
        "12"
    );
    let rows = query(&mut store, "SELECT id,media,checkpoint FROM sessions");
    assert_eq!(rows["rows"][0][0]["value"], "old");
    assert_eq!(rows["rows"][0][1]["value"], "AID/");
    assert_eq!(rows["rows"][0][2]["value"], "{\"version\":1}");
    store.close().unwrap();
}

#[test]
fn batch_is_atomic_and_connection_recovers_after_failure() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = RelationalStore::open(&directory.path().join("db.sqlite")).unwrap();
    store
        .request(
            "batch",
            &json!([command("CREATE TABLE items(id INTEGER PRIMARY KEY)")]).to_string(),
        )
        .unwrap();
    assert!(store
        .request(
            "batch",
            &json!([
                command("INSERT INTO items VALUES(1)"),
                command("INSERT INTO items VALUES(1)")
            ])
            .to_string()
        )
        .is_err());
    assert_eq!(
        query(&mut store, "SELECT count(*) FROM items")["rows"][0][0]["value"],
        "0"
    );
    store
        .request(
            "batch",
            &json!([command("INSERT INTO items VALUES(2)")]).to_string(),
        )
        .unwrap();
    assert_eq!(
        query(&mut store, "SELECT id FROM items")["rows"][0][0]["value"],
        "2"
    );
}

#[test]
fn parameters_round_trip_all_types_without_sql_interpolation() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = RelationalStore::open(&directory.path().join("db.sqlite")).unwrap();
    let parameters = json!([
        {"type":"null"}, {"type":"integer","value":"9223372036854775807"},
        {"type":"real","value":1.25}, {"type":"text","value":"'); DROP TABLE data; --"},
        {"type":"blob","value":"AP8="}
    ]);
    let request = json!({"sql":"SELECT ?1,?2,?3,?4,?5", "query":true,"parameters":parameters});
    let result: Value =
        serde_json::from_str(&store.request("query", &request.to_string()).unwrap()).unwrap();
    assert_eq!(result["rows"][0], parameters);
}

#[test]
fn host_cannot_escape_batch_transactions_or_silently_truncate() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = RelationalStore::open(&directory.path().join("db.sqlite")).unwrap();
    store
        .request(
            "batch",
            &json!([command("CREATE TABLE items(id INTEGER)")]).to_string(),
        )
        .unwrap();
    for sql in [
        "COMMIT",
        "ROLLBACK",
        "SAVEPOINT escape",
        "ATTACH DATABASE ':memory:' AS extra",
        "PRAGMA foreign_keys=OFF",
        "INSERT INTO items VALUES(2); DELETE FROM items",
    ] {
        assert!(
            store
                .request(
                    "batch",
                    &json!([command("INSERT INTO items VALUES(1)"), command(sql)]).to_string()
                )
                .is_err(),
            "{sql}"
        );
        assert_eq!(
            query(&mut store, "SELECT count(*) FROM items")["rows"][0][0]["value"],
            "0"
        );
    }
    assert!(store
        .request(
            "query",
            &json!({"sql":"INSERT INTO items VALUES(3)", "query":true}).to_string()
        )
        .is_err());
    assert!(store
        .request(
            "query",
            &json!({"sql":"SELECT 1 UNION ALL SELECT 2","query":true,"row_limit":1}).to_string()
        )
        .is_err());
}

#[test]
fn foreign_keys_and_schema_changes_are_transactional() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = RelationalStore::open(&directory.path().join("db.sqlite")).unwrap();
    store
        .request(
            "batch",
            &json!([
                command("CREATE TABLE parents(id INTEGER PRIMARY KEY)"),
                command("CREATE TABLE children(parent INTEGER REFERENCES parents(id))"),
                command("PRAGMA user_version=1")
            ])
            .to_string(),
        )
        .unwrap();
    assert!(store
        .request(
            "batch",
            &json!([
                command("ALTER TABLE parents ADD COLUMN name TEXT"),
                command("PRAGMA user_version=2"),
                command("INSERT INTO children VALUES(100)")
            ])
            .to_string()
        )
        .is_err());
    assert_eq!(
        query(&mut store, "PRAGMA user_version")["rows"][0][0]["value"],
        "1"
    );
    assert!(store
        .request(
            "query",
            &json!({"sql":"SELECT name FROM parents","query":true}).to_string()
        )
        .is_err());
}

#[test]
fn invalid_database_and_relative_paths_are_not_replaced() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("invalid.sqlite");
    std::fs::write(&path, b"not a SQLite file").unwrap();
    assert!(RelationalStore::open(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"not a SQLite file");
    assert!(RelationalStore::open(std::path::Path::new("relative.sqlite")).is_err());
}
