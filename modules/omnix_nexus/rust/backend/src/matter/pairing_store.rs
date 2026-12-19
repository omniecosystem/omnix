// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
//! Trusted-host pairing journal. SDK callbacks supply verification evidence;
//! this store does not perform device attestation or retain fabric secrets.
use omnix_storage::RelationalStore;
use serde_json::{json, Value};
use std::{
    fs::{File, OpenOptions},
    path::Path,
};

pub struct PairingStore {
    database: RelationalStore,
    scope: String,
    _lease: File,
}

fn text(value: impl AsRef<str>) -> Value {
    json!({"type":"text", "value":value.as_ref()})
}
fn integer(value: i64) -> Value {
    json!({"type":"integer", "value":value.to_string()})
}
fn command(sql: &str, parameters: Vec<Value>, query: bool) -> Value {
    json!({"sql":sql, "parameters":parameters, "query":query, "row_limit":129})
}
fn node(text: &str) -> Result<u64, String> {
    let value: u64 = text.parse().map_err(|_| "Invalid operational node ID")?;
    if value == 0 || value > 0xFFFF_FFEF_FFFF_FFFF || value.to_string() != text {
        return Err("Invalid operational node ID".into());
    }
    Ok(value)
}

impl PairingStore {
    /// Opens host-private SQLite state and quarantines attempts interrupted by
    /// a previous owner. The scope is a host-derived SHA-256 fabric identity,
    /// not a display name, model argument or SDK fabric index.
    pub fn open(path: &Path, scope: &str) -> Result<Self, String> {
        if !path.is_absolute()
            || scope.len() != 64
            || !scope
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return Err("Pairing store requires an absolute path and SHA-256 fabric scope".into());
        }
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or("Invalid database filename")?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let lease = options
            .open(path.with_file_name(format!("{name}.matter-lock")))
            .map_err(|_| "Pairing lease unavailable")?;
        lease
            .try_lock()
            .map_err(|_| "Pairing database already has an owner")?;
        let database = RelationalStore::open(path).map_err(|error| error.to_string())?;
        let mut store = Self {
            database,
            scope: scope.into(),
            _lease: lease,
        };
        store.batch(vec![command(
            "CREATE TABLE IF NOT EXISTS omnix_matter_pairings_v1 (attempt INTEGER PRIMARY KEY AUTOINCREMENT, scope TEXT NOT NULL, node TEXT NOT NULL, state TEXT NOT NULL CHECK(state IN ('pending','verified','failed','uncertain','revoked')), UNIQUE(scope,node))", vec![], false),
            command("CREATE UNIQUE INDEX IF NOT EXISTS omnix_matter_pending_v1 ON omnix_matter_pairings_v1(scope) WHERE state='pending'", vec![], false),
            command("UPDATE omnix_matter_pairings_v1 SET state='uncertain' WHERE state='pending'", vec![], false),
        ])?;
        Ok(store)
    }

    pub fn scope(&self) -> &str {
        &self.scope
    }

    fn batch(&mut self, commands: Vec<Value>) -> Result<Value, String> {
        let output = self
            .database
            .request("batch", &Value::Array(commands).to_string())?;
        serde_json::from_str(&output).map_err(|_| "Invalid SQLite result".into())
    }
    fn query(&mut self, sql: &str, parameters: Vec<Value>) -> Result<Value, String> {
        let output = self
            .database
            .request("query", &command(sql, parameters, true).to_string())?;
        serde_json::from_str(&output).map_err(|_| "Invalid SQLite result".into())
    }

    /// Persists intent before the SDK runs. Node IDs are never reused, including
    /// after failure or local revocation, so late callbacks cannot target a new attempt.
    pub fn begin(&mut self, node_id: &str) -> Result<i64, String> {
        node(node_id)?;
        let result = self.batch(vec![
            command("INSERT INTO omnix_matter_pairings_v1(scope,node,state) SELECT ?,?,'pending' WHERE (SELECT count(*) FROM omnix_matter_pairings_v1 WHERE scope=? AND state IN ('pending','verified')) < 128", vec![text(&self.scope),text(node_id),text(&self.scope)], false),
            command("SELECT last_insert_rowid()", vec![], true),
        ])?;
        if result[0]["changed"].as_u64() != Some(1) {
            return Err("Pairing catalogue is full".into());
        }
        result[1]["rows"][0][0]["value"]
            .as_str()
            .and_then(|value| value.parse().ok())
            .filter(|value| *value > 0)
            .ok_or("Invalid pairing attempt ID".into())
    }

    fn transition(&mut self, attempt: i64, node_id: &str, state: &str) -> Result<(), String> {
        node(node_id)?;
        if attempt <= 0 {
            return Err("Invalid pairing attempt".into());
        }
        let result = self.batch(vec![command(
            "UPDATE omnix_matter_pairings_v1 SET state=? WHERE attempt=? AND scope=? AND node=? AND state='pending'",
            vec![text(state),integer(attempt),text(&self.scope),text(node_id)], false)])?;
        if result[0]["changed"].as_u64() != Some(1) {
            return Err("Pairing attempt is stale or not pending".into());
        }
        Ok(())
    }

    /// Trusted SDK evidence only: never expose this method as a model tool.
    pub fn verified(
        &mut self,
        attempt: i64,
        node_id: &str,
        attested: bool,
        completed: bool,
    ) -> Result<(), String> {
        if !attested || !completed {
            return Err("Attestation and commissioning success are both required".into());
        }
        self.transition(attempt, node_id, "verified")
    }

    pub fn failed(&mut self, attempt: i64, node_id: &str) -> Result<(), String> {
        self.transition(attempt, node_id, "failed")
    }

    /// Immediately removes local action eligibility, not the device's fabric.
    /// Remote unpairing is a separate SDK operation and must not be inferred.
    pub fn revoke(&mut self, node_id: &str) -> Result<(), String> {
        node(node_id)?;
        self.batch(vec![command("UPDATE omnix_matter_pairings_v1 SET state='revoked' WHERE scope=? AND node=? AND state='verified'", vec![text(&self.scope),text(node_id)], false)])?;
        Ok(())
    }

    pub fn state(&mut self, node_id: &str) -> Result<Option<String>, String> {
        node(node_id)?;
        let result = self.query(
            "SELECT state FROM omnix_matter_pairings_v1 WHERE scope=? AND node=?",
            vec![text(&self.scope), text(node_id)],
        )?;
        result["rows"]
            .as_array()
            .ok_or("Invalid pairing state result")?
            .first()
            .map(|row| {
                row[0]["value"]
                    .as_str()
                    .map(String::from)
                    .ok_or("Invalid pairing state".into())
            })
            .transpose()
    }

    /// Returns verified rows only; pending, failed and uncertain rows stay inert.
    pub fn paired_nodes(&mut self) -> Result<Vec<u64>, String> {
        let result = self.query("SELECT node FROM omnix_matter_pairings_v1 WHERE scope=? AND state='verified' ORDER BY length(node),node", vec![text(&self.scope)])?;
        let rows = result["rows"]
            .as_array()
            .ok_or("Invalid paired catalogue")?;
        let values = rows
            .iter()
            .map(|row| node(row[0]["value"].as_str().ok_or("Invalid paired node")?))
            .collect::<Result<Vec<_>, String>>()?;
        super::host::validate_paired_nodes(values).map_err(|_| "Invalid paired catalogue".into())
    }
}
