// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Host-defined relational schemas, without a dependency on an inference runtime.
//! SQL is a trusted application API, not a model-facing tool or sandbox.

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use rusqlite::{
    hooks::{AuthAction, AuthContext, Authorization},
    params_from_iter,
    types::{Value as SqlValue, ValueRef},
    Connection, OpenFlags, TransactionBehavior,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::Path, time::Duration};

/// A serialized SQLite connection whose schema and migrations belong to the host.
pub struct RelationalStore(Connection);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Command {
    sql: String,
    #[serde(default)]
    parameters: Vec<Value>,
    #[serde(default)]
    query: bool,
    #[serde(default = "default_row_limit")]
    row_limit: usize,
}
fn default_row_limit() -> usize {
    10_000
}

impl RelationalStore {
    /// Opens an unencrypted file without creating tables or changing schema versions.
    pub fn open(path: &Path) -> Result<Self, String> {
        if !path.is_absolute() || path.file_name().is_none() {
            return Err("SQLite requires an absolute database file path".into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)
            {
                Ok(_) => (),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(e.to_string()),
            }
        }
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(error)?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(error)?;
        // Reject unreadable/encrypted files; never replace or reset them.
        connection
            .query_row("SELECT count(*) FROM sqlite_master", [], |r| {
                r.get::<_, i64>(0)
            })
            .map_err(error)?;
        connection
            .pragma_update(None, "foreign_keys", true)
            .map_err(error)?;
        Ok(Self(connection))
    }

    /// Executes a query, a read-only snapshot batch, or an atomic write batch.
    ///
    /// Values use tagged JSON: null, integer (decimal string), real, text or blob
    /// (base64, with legacy byte-array input accepted). Row limits fail explicitly.
    /// Host SQL may manage tables and user_version, but cannot control transactions,
    /// attach files, or change connection pragmas through this interface.
    /// Generic memory-init/project/neighborhood/delete operations manage a
    /// source-backed graph on the same connection without inference dependencies.
    pub fn request(&mut self, operation: &str, payload: &str) -> Result<String, String> {
        match operation {
            "memory-init"
            | "memory-project"
            | "memory-neighborhood"
            | "memory-delete"
            | "memory-index" => crate::memory::request(&mut self.0, operation, payload),
            "backup" => {
                let destination: String =
                    serde_json::from_str(payload).map_err(|e| e.to_string())?;
                let path = Path::new(&destination);
                if !path.is_absolute() || path.file_name().is_none() {
                    return Err("Backup requires an absolute file path".into());
                }
                let mut options = std::fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                drop(
                    options
                        .open(path)
                        .map_err(|e| format!("Could not create new backup: {e}"))?,
                );
                self.0.backup("main", path, None).map_err(error)?;
                Ok("null".into())
            }
            "query" => {
                let command: Command = serde_json::from_str(payload).map_err(|e| e.to_string())?;
                if !command.query {
                    return Err("Query requires query=true".into());
                }
                authorize(&self.0);
                let result = run(&self.0, &command, true);
                clear_authorizer(&self.0);
                result.map(|v| v.to_string())
            }
            "batch" | "read-batch" => {
                let commands: Vec<Command> =
                    serde_json::from_str(payload).map_err(|e| e.to_string())?;
                let read_only = operation == "read-batch";
                if read_only && commands.iter().any(|command| !command.query) {
                    return Err("Read batches require query commands".into());
                }
                let transaction = self
                    .0
                    .transaction_with_behavior(if read_only {
                        TransactionBehavior::Deferred
                    } else {
                        TransactionBehavior::Immediate
                    })
                    .map_err(error)?;
                authorize(&transaction);
                let results: Result<Vec<Value>, String> = commands
                    .iter()
                    .map(|c| run(&transaction, c, read_only))
                    .collect();
                clear_authorizer(&transaction);
                let results = results?;
                transaction.commit().map_err(error)?;
                Ok(Value::Array(results).to_string())
            }
            _ => Err("Unknown relational storage operation".into()),
        }
    }

    /// Closes the connection after the host has drained accepted requests.
    pub fn close(self) -> Result<(), String> {
        self.0.close().map_err(|(_, e)| error(e))
    }
}

fn authorize(connection: &Connection) {
    connection.authorizer(Some(|context: AuthContext<'_>| match context.action {
        AuthAction::Transaction { .. }
        | AuthAction::Savepoint { .. }
        | AuthAction::Attach { .. }
        | AuthAction::Detach { .. } => Authorization::Deny,
        AuthAction::Pragma {
            pragma_name,
            pragma_value: Some(_),
        } if ![
            "user_version",
            "table_info",
            "table_xinfo",
            "index_list",
            "index_info",
            "index_xinfo",
            "foreign_key_list",
        ]
        .iter()
        .any(|name| pragma_name.eq_ignore_ascii_case(name)) =>
        {
            Authorization::Deny
        }
        _ => Authorization::Allow,
    }));
}
fn clear_authorizer(connection: &Connection) {
    connection.authorizer(None::<fn(AuthContext<'_>) -> Authorization>);
}
fn error(error: rusqlite::Error) -> String {
    format!("SQLite: {error}")
}

fn decode(value: &Value) -> Result<SqlValue, String> {
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .ok_or("Missing SQLite value type")?;
    let data = &value["value"];
    match kind {
        "null" if data.is_null() => Ok(SqlValue::Null),
        "integer" => data
            .as_str()
            .and_then(|v| v.parse::<i64>().ok())
            .map(SqlValue::Integer)
            .ok_or("Invalid SQLite integer".into()),
        "real" => data
            .as_f64()
            .filter(|v| v.is_finite())
            .map(SqlValue::Real)
            .ok_or("Invalid SQLite real".into()),
        "text" => data
            .as_str()
            .map(|v| SqlValue::Text(v.into()))
            .ok_or("Invalid SQLite text".into()),
        "blob" => {
            if let Some(encoded) = data.as_str() {
                return BASE64
                    .decode(encoded)
                    .map(SqlValue::Blob)
                    .map_err(|_| "Invalid SQLite base64 blob".into());
            }
            let bytes = data
                .as_array()
                .ok_or("Invalid SQLite blob")?
                .iter()
                .map(|v| {
                    v.as_u64()
                        .filter(|v| *v <= 255)
                        .map(|v| v as u8)
                        .ok_or("Invalid SQLite byte".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(SqlValue::Blob(bytes))
        }
        _ => Err("Unsupported SQLite value type".into()),
    }
}
fn encode(value: ValueRef<'_>) -> Result<Value, String> {
    Ok(match value {
        ValueRef::Null => json!({"type":"null"}),
        ValueRef::Integer(v) => json!({"type":"integer","value":v.to_string()}),
        ValueRef::Real(v) if v.is_finite() => json!({"type":"real","value":v}),
        ValueRef::Text(v) => {
            json!({"type":"text","value":std::str::from_utf8(v).map_err(|_| "Invalid SQLite UTF-8")?})
        }
        ValueRef::Blob(v) => json!({"type":"blob","value":BASE64.encode(v)}),
        _ => return Err("Non-finite SQLite real is unsupported".into()),
    })
}
fn run(connection: &Connection, command: &Command, read_only: bool) -> Result<Value, String> {
    if command.row_limit == 0 || command.row_limit > 100_000 {
        return Err("Invalid SQLite row limit".into());
    }
    let parameters = command
        .parameters
        .iter()
        .map(decode)
        .collect::<Result<Vec<_>, _>>()?;
    let mut statement = connection.prepare(&command.sql).map_err(error)?;
    if read_only && !statement.readonly() {
        return Err("Query must be read-only".into());
    }
    if command.query {
        let columns: Vec<String> = statement
            .column_names()
            .iter()
            .map(|s| (*s).into())
            .collect();
        let mut cursor = statement
            .query(params_from_iter(parameters))
            .map_err(error)?;
        let mut rows = Vec::new();
        while let Some(row) = cursor.next().map_err(error)? {
            if rows.len() == command.row_limit {
                return Err("SQLite row limit exceeded; use LIMIT and pagination".into());
            }
            rows.push(
                (0..columns.len())
                    .map(|i| encode(row.get_ref(i).map_err(error)?))
                    .collect::<Result<Vec<_>, String>>()?,
            );
        }
        Ok(json!({"columns":columns,"rows":rows,"changed":0}))
    } else {
        if statement.column_count() != 0 {
            return Err("Use a query command for statements returning columns".into());
        }
        let changed = statement
            .execute(params_from_iter(parameters))
            .map_err(error)?;
        Ok(json!({"columns":[],"rows":[],"changed":changed}))
    }
}
