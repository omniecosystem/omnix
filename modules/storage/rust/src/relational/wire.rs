//! Tagged JSON compatibility for native language bridges.
use super::*;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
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

impl Command {
    fn into_statement(self) -> Result<SqlStatement, String> {
        Ok(SqlStatement {
            sql: self.sql,
            parameters: self
                .parameters
                .iter()
                .map(decode)
                .collect::<Result<_, _>>()?,
            query: self.query,
            row_limit: self.row_limit,
        })
    }
}
fn encode(v: SqlValue) -> Value {
    match v {
        SqlValue::Null => json!({"type":"null"}),
        SqlValue::Integer(x) => json!({"type":"integer","value":x.to_string()}),
        SqlValue::Real(x) => json!({"type":"real","value":x}),
        SqlValue::Text(x) => json!({"type":"text","value":x}),
        SqlValue::Blob(x) => json!({"type":"blob","value":BASE64.encode(x)}),
    }
}
fn result(r: SqlResult) -> Value {
    let rows: Vec<Vec<_>> = r
        .rows
        .into_iter()
        .map(|row| row.into_iter().map(encode).collect())
        .collect();
    json!({"columns":r.columns,"rows":rows,"changed":r.changed})
}
impl RelationalStore {
    /// Compatibility entry point for native bindings. Rust clients use typed operations.
    #[doc(hidden)]
    pub fn request(&mut self, operation: &str, payload: &str) -> Result<String, String> {
        self.request_sql(operation, payload)
            .map_err(|e| e.to_string())
    }

    /// SQLite bridge entry point that retains error categories for native consumers.
    #[doc(hidden)]
    pub fn request_sql(&mut self, operation: &str, payload: &str) -> Result<String, SqlError> {
        #[cfg(feature = "graph")]
        if matches!(
            operation,
            "memory-init"
                | "memory-project"
                | "memory-neighborhood"
                | "memory-delete"
                | "memory-index"
        ) {
            return crate::graph::request(&mut self.0, operation, payload).map_err(SqlError::Wire);
        }
        match operation {
            "backup" => {
                let path: String =
                    serde_json::from_str(payload).map_err(|e| SqlError::Wire(e.to_string()))?;
                self.backup(Path::new(&path))?;
                Ok("null".into())
            }
            "query" => {
                let cmd = serde_json::from_str::<Command>(payload)
                    .map_err(|e| SqlError::Wire(e.to_string()))?
                    .into_statement()
                    .map_err(SqlError::Wire)?;
                if !cmd.query {
                    return Err(SqlError::Invalid("Query requires query=true"));
                }
                self.execute_query(&cmd).map(|r| result(r).to_string())
            }
            "batch" | "read-batch" => {
                let cmds = serde_json::from_str::<Vec<Command>>(payload)
                    .map_err(|e| SqlError::Wire(e.to_string()))?
                    .into_iter()
                    .map(Command::into_statement)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(SqlError::Wire)?;
                let results = if operation == "read-batch" {
                    self.read_batch(&cmds)
                } else {
                    self.batch(&cmds)
                };
                Ok(Value::Array(results?.into_iter().map(result).collect()).to_string())
            }
            _ => Err(SqlError::Invalid("Unknown relational storage operation")),
        }
    }
}
