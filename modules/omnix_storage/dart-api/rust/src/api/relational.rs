// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

#[cfg(all(feature = "sqlite", not(target_arch = "wasm32")))]
mod native {
    use omnix_storage::RelationalStore;
    use std::{
        collections::HashMap,
        path::Path,
        sync::{
            atomic::{AtomicU64, Ordering},
            Arc, Mutex, OnceLock,
        },
    };

    type Store = Arc<Mutex<Option<RelationalStore>>>;
    static STORES: OnceLock<Mutex<HashMap<u64, Store>>> = OnceLock::new();
    static NEXT: AtomicU64 = AtomicU64::new(1);
    fn stores() -> &'static Mutex<HashMap<u64, Store>> {
        STORES.get_or_init(|| Mutex::new(HashMap::new()))
    }

    #[flutter_rust_bridge::frb(ignore)]
    pub async fn open(path: String) -> Result<u64, String> {
        tokio::task::spawn_blocking(move || {
            let store =
                RelationalStore::open(Path::new(&path)).map_err(|error| error.to_string())?;
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            stores()
                .lock()
                .map_err(|_| "SQLite registry unavailable")?
                .insert(id, Arc::new(Mutex::new(Some(store))));
            Ok(id)
        })
        .await
        .map_err(|_| "SQLite worker failed")?
    }
    #[flutter_rust_bridge::frb(ignore)]
    pub async fn request(id: u64, operation: String, payload: String) -> Result<String, String> {
        let store = stores()
            .lock()
            .map_err(|_| "SQLite registry unavailable")?
            .get(&id)
            .cloned()
            .ok_or("SQLite store is closed")?;
        tokio::task::spawn_blocking(move || {
            store
                .lock()
                .map_err(|_| "SQLite connection unavailable")?
                .as_mut()
                .ok_or("SQLite store is closed")?
                .request(&operation, &payload)
        })
        .await
        .map_err(|_| "SQLite worker failed")?
    }
    #[flutter_rust_bridge::frb(ignore)]
    pub async fn close(id: u64) -> Result<(), String> {
        let store = stores()
            .lock()
            .map_err(|_| "SQLite registry unavailable")?
            .remove(&id);
        tokio::task::spawn_blocking(move || {
            if let Some(store) = store {
                if let Some(connection) = store
                    .lock()
                    .map_err(|_| "SQLite connection unavailable")?
                    .take()
                {
                    connection.close().map_err(|error| error.to_string())?;
                }
            }
            Ok(())
        })
        .await
        .map_err(|_| "SQLite worker failed")?
    }
}

pub async fn sqlite_open(path: String) -> Result<u64, String> {
    #[cfg(all(feature = "sqlite", not(target_arch = "wasm32")))]
    {
        native::open(path).await
    }
    #[cfg(not(all(feature = "sqlite", not(target_arch = "wasm32"))))]
    {
        let _ = path;
        Err("SQLite was not selected or is unsupported on this platform".into())
    }
}
pub async fn sqlite_request(id: u64, operation: String, payload: String) -> Result<String, String> {
    #[cfg(all(feature = "sqlite", not(target_arch = "wasm32")))]
    {
        native::request(id, operation, payload).await
    }
    #[cfg(not(all(feature = "sqlite", not(target_arch = "wasm32"))))]
    {
        let _ = (id, operation, payload);
        Err("SQLite was not selected or is unsupported on this platform".into())
    }
}
pub async fn sqlite_close(id: u64) -> Result<(), String> {
    #[cfg(all(feature = "sqlite", not(target_arch = "wasm32")))]
    {
        native::close(id).await
    }
    #[cfg(not(all(feature = "sqlite", not(target_arch = "wasm32"))))]
    {
        let _ = id;
        Ok(())
    }
}

#[cfg(all(test, feature = "sqlite", not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn async_bridge_owns_connection_until_close_and_reopens_durably() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(async {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("bridge.sqlite").to_string_lossy().into_owned();
            let id = sqlite_open(path.clone()).await.unwrap();
            sqlite_request(id, "batch".into(), r#"[
                {"sql":"CREATE TABLE notes(id TEXT PRIMARY KEY, body TEXT)"},
                {"sql":"INSERT INTO notes VALUES(?1,?2)","parameters":[{"type":"text","value":"one"},{"type":"text","value":"kept"}]}
            ]"#.into()).await.unwrap();
            sqlite_close(id).await.unwrap();
            assert!(sqlite_request(id, "query".into(), r#"{"sql":"SELECT * FROM notes","query":true}"#.into()).await.is_err());
            let reopened = sqlite_open(path).await.unwrap();
            let result = sqlite_request(reopened, "query".into(), r#"{"sql":"SELECT body FROM notes","query":true}"#.into()).await.unwrap();
            assert!(result.contains("kept"));
            sqlite_close(reopened).await.unwrap();
            sqlite_close(reopened).await.unwrap();
        });
    }
}
