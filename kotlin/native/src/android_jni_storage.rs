// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::storage::RelationalStore;
use std::{
    collections::HashMap,
    path::Path,
    sync::{atomic::AtomicU64, Mutex, OnceLock},
};
type Stores = HashMap<u64, Arc<Mutex<RelationalStore>>>;
static STORES: OnceLock<Mutex<Stores>> = OnceLock::new();
static NEXT: AtomicU64 = AtomicU64::new(1);
fn stores() -> &'static Mutex<Stores> {
    STORES.get_or_init(Default::default)
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_storageOpen(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
) -> jlong {
    boundary(&mut env, |env| {
        let path = text(env, &path, 32768)?;
        let store = RelationalStore::open(Path::new(&path)).map_err(|error| error.to_string())?;
        let id = NEXT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                n.checked_add(1).filter(|n| *n <= i64::MAX as u64)
            })
            .map_err(|_| "Storage handle overflow")?;
        stores()
            .lock()
            .map_err(|_| "Storage registry unavailable")?
            .insert(id, Arc::new(Mutex::new(store)));
        Ok(id as jlong)
    })
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_storageRequest(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
    operation: JString,
    payload: JString,
) -> jstring {
    boundary(&mut env, |env| {
        let operation = text(env, &operation, 64)?;
        let payload = text(env, &payload, 64 * 1024 * 1024)?;
        let store = stores()
            .lock()
            .map_err(|_| "Storage registry unavailable")?
            .get(&handle(id)?)
            .cloned()
            .ok_or("Storage closed")?;
        let result = store
            .lock()
            .map_err(|_| "Storage unavailable")?
            .request(&operation, &payload)?;
        Ok(env
            .new_string(result)
            .map_err(|_| "Storage result encoding failed")?
            .into_raw())
    })
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_storageClose(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
) {
    boundary(&mut env, |_| {
        let store = stores()
            .lock()
            .map_err(|_| "Storage registry unavailable")?
            .remove(&handle(id)?);
        if let Some(store) = store {
            drop(store.lock().map_err(|_| "Storage unavailable")?);
        }
        Ok(())
    });
}
