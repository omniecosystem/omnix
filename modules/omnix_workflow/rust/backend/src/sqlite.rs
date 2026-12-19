//! Durable workflow journal with exclusive execution ownership.
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use std::{fs::File, path::Path, time::Duration};

/// A single-owner workflow database. The owner lock is released on drop/crash.
/// Keep the sidecar lock file: deleting it can allow concurrent owners.
pub struct SqliteJournal {
    connection: Connection,
    _owner: Option<File>,
}
impl crate::Journal for SqliteJournal {
    fn load(&mut self, id: &str) -> Result<Option<crate::Progress>, String> {
        self.read(id)?
            .map(|raw| serde_json::from_str(&raw).map_err(|_| "Invalid workflow checkpoint".into()))
            .transpose()
    }

    fn save(&mut self, progress: &crate::Progress) -> Result<(), String> {
        let snapshot = serde_json::to_string(progress).map_err(|_| "Workflow encoding failed")?;
        self.write(&progress.id, &snapshot)
    }
}

impl SqliteJournal {
    /// Reads committed checkpoints without acquiring execution ownership.
    /// All reads share one SQLite snapshot; this connection cannot write.
    pub fn open_read_only(path: &Path) -> Result<Self, String> {
        if !path.is_absolute() || path.file_name().is_none() {
            return Err("Workflow storage requires an absolute database path".into());
        }
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "Could not read workflow database")?;
        connection
            .busy_timeout(Duration::from_secs(1))
            .map_err(|e| e.to_string())?;
        connection
            .execute_batch("BEGIN DEFERRED")
            .map_err(|e| e.to_string())?;
        let app: i64 = connection
            .pragma_query_value(None, "application_id", |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if app == 0x4f4d574a && version == 1 {
            return Err("Workflow read schema migration required".into());
        }
        if app != 0x4f4d574a || version != 2 {
            return Err("Unsupported workflow database for snapshot reading".into());
        }
        Ok(Self {
            connection,
            _owner: None,
        })
    }
    pub fn open(path: &Path) -> Result<Self, String> {
        if !path.is_absolute() || path.file_name().is_none() {
            return Err("Workflow storage requires an absolute database path".into());
        }
        let mut options = std::fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        drop(
            options
                .open(path)
                .map_err(|_| "Could not open workflow database")?,
        );
        let path = path
            .canonicalize()
            .map_err(|_| "Could not resolve workflow database")?;
        let mut lock_name = path.as_os_str().to_os_string();
        lock_name.push(".owner");
        let owner = options
            .open(Path::new(&lock_name))
            .map_err(|_| "Could not open workflow owner lock")?;
        owner
            .try_lock()
            .map_err(|_| "Workflow database is already owned or locking is unavailable")?;
        let mut connection =
            Connection::open(path).map_err(|_| "Could not open workflow database")?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(|e| e.to_string())?;
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let app: i64 = tx
            .pragma_query_value(None, "application_id", |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let version: i64 = tx
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|e| e.to_string())?;
        match (app, version) {
            (0, 0) => {
                let tables: i64 = tx
                    .query_row(
                        "SELECT count(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'",
                        [],
                        |r| r.get(0),
                    )
                    .map_err(|e| e.to_string())?;
                if tables != 0 {
                    return Err("Not an Omnix workflow database; no migration performed".into());
                }
                tx.execute_batch("CREATE TABLE workflow_snapshots(id TEXT PRIMARY KEY NOT NULL, snapshot TEXT NOT NULL);").map_err(|e| e.to_string())?;
                tx.pragma_update(None, "application_id", 0x4f4d574a_i64)
                    .map_err(|e| e.to_string())?;
                tx.pragma_update(None, "user_version", 1)
                    .map_err(|e| e.to_string())?;
            }
            (0x4f4d574a, 1 | 2) => {
                tx.prepare("SELECT id, snapshot FROM workflow_snapshots LIMIT 0")
                    .map_err(|e| e.to_string())?;
            }
            _ => return Err("Unsupported workflow database; no migration performed".into()),
        }
        tx.execute_batch("CREATE TABLE IF NOT EXISTS workflow_archive(sequence INTEGER PRIMARY KEY AUTOINCREMENT, namespace TEXT NOT NULL, identity TEXT NOT NULL, snapshot TEXT NOT NULL, UNIQUE(namespace, identity));")
            .map_err(|e| e.to_string())?;
        tx.pragma_update(None, "user_version", 2)
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        connection
            .pragma_update(None, "journal_mode", "WAL")
            .map_err(|e| e.to_string())?;
        connection
            .pragma_update(None, "synchronous", "FULL")
            .map_err(|e| e.to_string())?;
        Ok(Self {
            connection,
            _owner: Some(owner),
        })
    }
    pub fn read(&self, id: &str) -> Result<Option<String>, String> {
        let result: Option<String> = self
            .connection
            .query_row(
                "SELECT snapshot FROM workflow_snapshots WHERE id=?1",
                [id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if result.as_ref().is_some_and(|s| s.len() > 1_048_576) {
            return Err("Oversized workflow snapshot".into());
        }
        Ok(result)
    }
    pub fn write(&mut self, id: &str, snapshot: &str) -> Result<(), String> {
        if id.is_empty() || id.len() > 128 || snapshot.len() > 1_048_576 {
            return Err("Invalid workflow snapshot bounds".into());
        }
        let _: serde_json::Value =
            serde_json::from_str(snapshot).map_err(|_| "Invalid workflow JSON")?;
        self.connection.execute("INSERT INTO workflow_snapshots(id,snapshot) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET snapshot=excluded.snapshot", params![id,snapshot]).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Atomically archives immutable records and updates their owning snapshot.
    pub fn archive_and_write(
        &mut self,
        id: &str,
        snapshot: &str,
        records: &[(String, String, String)],
    ) -> Result<(), String> {
        if id.is_empty() || id.len() > 128 || snapshot.len() > 1_048_576 {
            return Err("Invalid workflow snapshot bounds".into());
        }
        serde_json::from_str::<serde_json::Value>(snapshot).map_err(|_| "Invalid workflow JSON")?;
        let tx = self.connection.transaction().map_err(|e| e.to_string())?;
        for (namespace, identity, value) in records {
            if namespace.is_empty()
                || namespace.len() > 128
                || identity.is_empty()
                || identity.len() > 1024
                || value.len() > 1_048_576
            {
                return Err("Invalid workflow archive bounds".into());
            }
            serde_json::from_str::<serde_json::Value>(value).map_err(|_| "Invalid archive JSON")?;
            let existing: Option<String> = tx
                .query_row(
                    "SELECT snapshot FROM workflow_archive WHERE namespace=?1 AND identity=?2",
                    params![namespace, identity],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            match existing {
                Some(existing) if existing != *value => {
                    return Err("Archive identity conflict".into())
                }
                Some(_) => {}
                None => {
                    tx.execute("INSERT INTO workflow_archive(namespace,identity,snapshot) VALUES(?1,?2,?3)", params![namespace,identity,value]).map_err(|e| e.to_string())?;
                }
            }
        }
        tx.execute("INSERT INTO workflow_snapshots(id,snapshot) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET snapshot=excluded.snapshot", params![id,snapshot]).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn archived(&self, namespace: &str, identity: &str) -> Result<Option<String>, String> {
        self.connection
            .query_row(
                "SELECT snapshot FROM workflow_archive WHERE namespace=?1 AND identity=?2",
                params![namespace, identity],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    /// Newest-first keyset pagination; inserting new records does not shift pages.
    pub fn archive_page(
        &self,
        namespace: &str,
        before: Option<i64>,
        limit: usize,
    ) -> Result<Vec<(i64, String)>, String> {
        if limit == 0 || limit > 129 || before.is_some_and(|n| n <= 0) {
            return Err("Invalid archive page".into());
        }
        let mut query = self.connection.prepare("SELECT sequence,snapshot FROM workflow_archive WHERE namespace=?1 AND (?2 IS NULL OR sequence < ?2) ORDER BY sequence DESC LIMIT ?3").map_err(|e| e.to_string())?;
        let rows = query
            .query_map(params![namespace, before, limit], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readers_observe_committed_results_without_preempting_owner() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jobs.sqlite");
        let mut owner = SqliteJournal::open(&path).unwrap();
        owner.write("job", r#"{"state":"Running"}"#).unwrap();
        let mut reader = SqliteJournal::open_read_only(&path).unwrap();
        assert_eq!(
            reader.read("job").unwrap().unwrap(),
            r#"{"state":"Running"}"#
        );
        owner.write("job", r#"{"state":"Succeeded"}"#).unwrap();
        assert_eq!(
            reader.read("job").unwrap().unwrap(),
            r#"{"state":"Running"}"#
        );
        assert!(reader.write("job", "{}").is_err());
        assert!(SqliteJournal::open(&path).is_err());
        drop(reader);
        let next = SqliteJournal::open_read_only(&path).unwrap();
        assert_eq!(
            next.read("job").unwrap().unwrap(),
            r#"{"state":"Succeeded"}"#
        );
    }
    #[test]
    fn archive_cursor_does_not_shift_when_new_records_arrive() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jobs.sqlite");
        let mut store = SqliteJournal::open(&path).unwrap();
        for id in ["one", "two"] {
            store
                .archive_and_write(
                    "catalogue",
                    "{}",
                    &[("receipt".into(), id.into(), json_string(id))],
                )
                .unwrap();
        }
        let first = store.archive_page("receipt", None, 1).unwrap();
        store
            .archive_and_write(
                "catalogue",
                "{}",
                &[("receipt".into(), "three".into(), json_string("three"))],
            )
            .unwrap();
        let next = store.archive_page("receipt", Some(first[0].0), 1).unwrap();
        assert_eq!(next[0].1, json_string("one"));
        assert!(store
            .archive_page("receipt", Some(next[0].0), 1)
            .unwrap()
            .is_empty());
    }
    fn json_string(value: &str) -> String {
        serde_json::to_string(value).unwrap()
    }
    #[test]
    fn archive_conflicts_roll_back_snapshot_and_all_records() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jobs.sqlite");
        let mut store = SqliteJournal::open(&path).unwrap();
        store
            .archive_and_write(
                "catalogue",
                "{\"active\":1}",
                &[("receipt".into(), "one".into(), "{}".into())],
            )
            .unwrap();
        assert!(store
            .archive_and_write(
                "catalogue",
                "{\"active\":0}",
                &[
                    ("receipt".into(), "two".into(), "{}".into()),
                    ("receipt".into(), "one".into(), "{\"changed\":true}".into()),
                ]
            )
            .is_err());
        drop(store);
        let store = SqliteJournal::open(&path).unwrap();
        assert_eq!(store.read("catalogue").unwrap().unwrap(), "{\"active\":1}");
        assert!(store.archived("receipt", "two").unwrap().is_none());
        assert_eq!(store.archive_page("receipt", None, 2).unwrap().len(), 1);
    }

    #[test]
    fn version_one_migration_preserves_snapshots_and_reopens() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jobs.sqlite");
        let db = Connection::open(&path).unwrap();
        db.execute_batch("PRAGMA application_id=1330468682; PRAGMA user_version=1; CREATE TABLE workflow_snapshots(id TEXT PRIMARY KEY NOT NULL,snapshot TEXT NOT NULL); INSERT INTO workflow_snapshots VALUES('keep','{}');").unwrap();
        drop(db);
        assert!(
            matches!(SqliteJournal::open_read_only(&path), Err(reason) if reason == "Workflow read schema migration required")
        );
        let store = SqliteJournal::open(&path).unwrap();
        assert_eq!(store.read("keep").unwrap().as_deref(), Some("{}"));
        drop(store);
        assert!(SqliteJournal::open(&path).is_ok());
    }
    #[test]
    fn exclusive_owner_and_durable_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jobs.sqlite");
        let mut store = SqliteJournal::open(&path).unwrap();
        store.write("one", "{\"result\":null}").unwrap();
        assert!(SqliteJournal::open(&path).is_err());
        drop(store);
        assert_eq!(
            SqliteJournal::open(&path)
                .unwrap()
                .read("one")
                .unwrap()
                .as_deref(),
            Some("{\"result\":null}")
        );
    }
    #[test]
    fn foreign_database_is_not_migrated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("foreign.sqlite");
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE precious(value TEXT); INSERT INTO precious VALUES('keep');")
            .unwrap();
        assert!(SqliteJournal::open(&path).is_err());
        assert_eq!(
            db.query_row("SELECT value FROM precious", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "keep"
        );
    }
}
