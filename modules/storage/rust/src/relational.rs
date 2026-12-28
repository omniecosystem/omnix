// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Host-defined relational schemas, without a dependency on an inference runtime.
//! SQL is a trusted application API, not a model-facing tool or sandbox.

use rusqlite::{
    hooks::{AuthAction, AuthContext, Authorization},
    params_from_iter,
    types::ValueRef,
    Connection, OpenFlags, TransactionBehavior,
};

use std::{path::Path, time::Duration};

/// A serialized SQLite connection whose schema and migrations belong to the host.
pub struct RelationalStore(Connection);

pub use rusqlite::types::Value as SqlValue;

#[derive(Debug)]
#[non_exhaustive]
pub enum SqlError {
    Invalid(&'static str),
    RowLimitExceeded,
    /// Invalid serialized command received from a language binding.
    Wire(String),
    Database(rusqlite::Error),
    Io(std::io::Error),
}

impl From<rusqlite::Error> for SqlError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

impl std::fmt::Display for SqlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Wire(message) => f.write_str(message),
            Self::Invalid(message) => f.write_str(message),
            Self::RowLimitExceeded => {
                f.write_str("SQLite row limit exceeded; use LIMIT and pagination")
            }
            Self::Database(e) => write!(f, "SQLite: {e}"),
            Self::Io(e) => write!(f, "SQLite file: {e}"),
        }
    }
}
impl std::error::Error for SqlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Database(e) => Some(e),
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

/// One parameterized operation in a transaction.
#[derive(Debug)]
pub struct SqlStatement {
    sql: String,
    parameters: Vec<SqlValue>,
    query: bool,
    row_limit: usize,
}

impl SqlStatement {
    /// Collect returned rows, including those from RETURNING in a write batch.
    pub fn query(sql: impl Into<String>, parameters: Vec<SqlValue>) -> Self {
        Self {
            sql: sql.into(),
            parameters,
            query: true,
            row_limit: default_row_limit(),
        }
    }
    /// Execute a statement without result columns.
    pub fn execute(sql: impl Into<String>, parameters: Vec<SqlValue>) -> Self {
        Self {
            query: false,
            ..Self::query(sql, parameters)
        }
    }
    /// Fail rather than truncate. Default 10,000, maximum 100,000.
    pub fn with_row_limit(mut self, limit: usize) -> Self {
        self.row_limit = limit;
        self
    }
}

/// A query result or an affected-row count.
#[derive(Debug)]
pub struct SqlResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<SqlValue>>,
    pub changed: usize,
}

mod wire;

fn default_row_limit() -> usize {
    10_000
}

impl RelationalStore {
    /// Opens an unencrypted file without creating tables or changing schema versions.
    pub fn open(path: &Path) -> Result<Self, SqlError> {
        Self::open_mode(path, false)
    }

    /// Opens an existing database without allowing writes or file creation.
    pub fn open_read_only(path: &Path) -> Result<Self, SqlError> {
        Self::open_mode(path, true)
    }

    fn open_mode(path: &Path, read_only: bool) -> Result<Self, SqlError> {
        if !path.is_absolute() || path.file_name().is_none() {
            return Err(SqlError::Invalid(
                "SQLite requires an absolute database file path",
            ));
        }
        #[cfg(unix)]
        if !read_only {
            use std::os::unix::fs::OpenOptionsExt;
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)
            {
                Ok(_) => (),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(SqlError::Io(e)),
            }
        }
        let mode = if read_only {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE
        };
        let connection = Connection::open_with_flags(path, mode | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        // Reject unreadable/encrypted files; never replace or reset them.
        connection.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
            r.get::<_, i64>(0)
        })?;
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok(Self(connection))
    }

    /// Execute one read-only query. Use a batch for writes or RETURNING.
    pub fn query(&mut self, sql: &str, parameters: &[SqlValue]) -> Result<SqlResult, SqlError> {
        self.execute_query(&SqlStatement::query(sql, parameters.to_vec()))
    }

    fn execute_query(&mut self, command: &SqlStatement) -> Result<SqlResult, SqlError> {
        authorize(&self.0);
        let result = run(&self.0, command, true);
        clear_authorizer(&self.0);
        result
    }

    /// Commit every statement together, rolling back on the first error.
    pub fn batch(&mut self, statements: &[SqlStatement]) -> Result<Vec<SqlResult>, SqlError> {
        self.transaction(statements, false)
    }

    /// Read all results from a single consistent snapshot.
    pub fn read_batch(&mut self, statements: &[SqlStatement]) -> Result<Vec<SqlResult>, SqlError> {
        if statements.iter().any(|s| !s.query) {
            return Err(SqlError::Invalid("Read batches require query commands"));
        }
        self.transaction(statements, true)
    }

    fn transaction(
        &mut self,
        statements: &[SqlStatement],
        read_only: bool,
    ) -> Result<Vec<SqlResult>, SqlError> {
        let tx = self.0.transaction_with_behavior(if read_only {
            TransactionBehavior::Deferred
        } else {
            TransactionBehavior::Immediate
        })?;
        authorize(&tx);
        let results: Result<Vec<_>, _> =
            statements.iter().map(|c| run(&tx, c, read_only)).collect();
        clear_authorizer(&tx);
        let results = results?;
        tx.commit()?;
        Ok(results)
    }

    /// Copy committed data to a new absolute path. Never overwrite an existing file.
    pub fn backup(&self, path: &Path) -> Result<(), SqlError> {
        if !path.is_absolute() || path.file_name().is_none() {
            return Err(SqlError::Invalid("Backup requires an absolute file path"));
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        drop(options.open(path).map_err(SqlError::Io)?);
        self.0.backup("main", path, None)?;
        Ok(())
    }

    /// Closes the connection after the host has drained accepted requests.
    pub fn close(self) -> Result<(), SqlError> {
        self.0.close().map_err(|(_, e)| SqlError::Database(e))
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
fn run(
    connection: &Connection,
    command: &SqlStatement,
    read_only: bool,
) -> Result<SqlResult, SqlError> {
    if command.row_limit == 0 || command.row_limit > 100_000 {
        return Err(SqlError::Invalid("Invalid SQLite row limit"));
    }
    if command
        .parameters
        .iter()
        .any(|v| matches!(v,SqlValue::Real(x) if !x.is_finite()))
    {
        return Err(SqlError::Invalid("Invalid SQLite real"));
    }
    let parameters = &command.parameters;
    let mut statement = connection.prepare(&command.sql)?;
    if read_only && !statement.readonly() {
        return Err(SqlError::Invalid("Query must be read-only"));
    }
    if command.query {
        let columns: Vec<String> = statement
            .column_names()
            .iter()
            .map(|s| (*s).into())
            .collect();
        let mut cursor = statement.query(params_from_iter(parameters))?;
        let mut rows = Vec::new();
        while let Some(row) = cursor.next()? {
            if rows.len() == command.row_limit {
                return Err(SqlError::RowLimitExceeded);
            }
            rows.push(
                (0..columns.len())
                    .map(|i| read_value(row.get_ref(i)?))
                    .collect::<Result<Vec<_>, SqlError>>()?,
            );
        }
        Ok(SqlResult {
            columns,
            rows,
            changed: 0,
        })
    } else {
        if statement.column_count() != 0 {
            return Err(SqlError::Invalid(
                "Use a query command for statements returning columns",
            ));
        }
        let changed = statement.execute(params_from_iter(parameters))?;
        Ok(SqlResult {
            columns: vec![],
            rows: vec![],
            changed,
        })
    }
}

fn read_value(value: ValueRef<'_>) -> Result<SqlValue, SqlError> {
    match value {
        ValueRef::Text(bytes) => std::str::from_utf8(bytes)
            .map(|s| SqlValue::Text(s.into()))
            .map_err(|_| SqlError::Invalid("Invalid SQLite UTF-8")),
        ValueRef::Real(x) if !x.is_finite() => {
            Err(SqlError::Invalid("Non-finite SQLite real is unsupported"))
        }
        other => Ok(other.into()),
    }
}
