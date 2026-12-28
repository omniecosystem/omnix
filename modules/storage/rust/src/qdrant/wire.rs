// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! JSON commands shared by vector bindings. Keep validation in QdrantStore.
use super::QdrantStore;
use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    id: u64,
    vector: Vec<f32>,
    metadata: Map<String, Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    vector: Vec<f32>,
    limit: usize,
    filter: Option<Filter>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Filter {
    field: String,
    value: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    id: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

fn decode<T: serde::de::DeserializeOwned>(payload: &str) -> Result<T, String> {
    if !payload.trim_start().starts_with('{') {
        return Err("Expected a vector request object".into());
    }
    serde_json::from_str(payload).map_err(|e| e.to_string())
}

impl QdrantStore {
    /// Binding entry point. Rust callers should use the typed methods directly.
    #[doc(hidden)]
    pub fn request(&self, operation: &str, payload: &str) -> Result<String, String> {
        match operation {
            "upsert" => {
                let point: Point = decode(payload)?;
                self.upsert(point.id, point.vector, point.metadata)?;
            }
            "search" => {
                let query: Search = decode(payload)?;
                let filter = query
                    .filter
                    .as_ref()
                    .map(|f| (f.field.as_str(), f.value.as_str()));
                let hits = self.search_with_options(query.vector, query.limit, filter, None)?;
                return serde_json::to_string(&hits).map_err(|e| e.to_string());
            }
            "metadata" => {
                let record = self.read_metadata(decode::<Key>(payload)?.id)?;
                return serde_json::to_string(&record).map_err(|e| e.to_string());
            }
            "delete" => self.delete(decode::<Key>(payload)?.id)?,
            "flush" => {
                decode::<Empty>(payload)?;
                self.flush()?;
            }
            "clear" => {
                decode::<Empty>(payload)?;
                self.clear()?;
            }
            _ => return Err("Unknown vector operation".into()),
        }
        Ok("null".into())
    }
}
