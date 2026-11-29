// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
//! Process-local Android journal handles over the selected Storage adapter.
use crate::nexus::matter::pairing_store::PairingStore;
use jni::{
    objects::{JClass, JObject, JString},
    sys::{jboolean, jlong, jobjectArray, jstring, JNI_TRUE},
    JNIEnv,
};
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc, Mutex, OnceLock,
    },
};

type Store = Arc<Mutex<PairingStore>>;
static STORES: OnceLock<Mutex<HashMap<i64, Store>>> = OnceLock::new();
static NEXT: AtomicI64 = AtomicI64::new(1);
fn stores() -> &'static Mutex<HashMap<i64, Store>> {
    STORES.get_or_init(|| Mutex::new(HashMap::new()))
}
fn string(env: &mut JNIEnv, value: JString) -> Result<String, String> {
    env.get_string(&value)
        .map(|value| value.into())
        .map_err(|_| "Invalid journal string".into())
}
fn with_store<T>(
    id: i64,
    operation: impl FnOnce(&mut PairingStore) -> Result<T, String>,
) -> Result<T, String> {
    let store = stores()
        .lock()
        .map_err(|_| "Pairing registry unavailable")?
        .get(&id)
        .cloned()
        .ok_or("Pairing store is closed")?;
    let mut store = store.lock().map_err(|_| "Pairing store unavailable")?;
    operation(&mut store)
}
fn invoke<T: Default>(
    mut env: JNIEnv,
    operation: impl FnOnce(&mut JNIEnv) -> Result<T, String>,
) -> T {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| operation(&mut env))) {
        Ok(Ok(result)) => result,
        result => {
            let message = match result {
                Ok(Err(error)) => error,
                _ => "Pairing storage worker failed".into(),
            };
            let _ = env.exception_clear();
            let _ = env.throw_new("java/lang/IllegalStateException", message);
            T::default()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_nexus_MatterPairingStore_nativeOpen(
    env: JNIEnv,
    _: JClass,
    path: JString,
    scope: JString,
) -> jlong {
    invoke(env, |env| {
        let path = string(env, path)?;
        let scope = string(env, scope)?;
        let store = PairingStore::open(Path::new(&path), &scope)?;
        let id = NEXT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| "Pairing registry exhausted")?;
        stores()
            .lock()
            .map_err(|_| "Pairing registry unavailable")?
            .insert(id, Arc::new(Mutex::new(store)));
        Ok(id)
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_nexus_MatterPairingStore_nativeBegin(
    env: JNIEnv,
    _: JClass,
    handle: jlong,
    node: JString,
) -> jlong {
    invoke(env, |env| {
        let node = string(env, node)?;
        with_store(handle, |store| store.begin(&node))
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_nexus_MatterPairingStore_nativeFinish(
    env: JNIEnv,
    _: JClass,
    handle: jlong,
    attempt: jlong,
    node: JString,
    verified: jboolean,
) {
    invoke(env, |env| {
        let node = string(env, node)?;
        with_store(handle, |store| {
            if verified == JNI_TRUE {
                store.verified(attempt, &node, true, true)
            } else {
                store.failed(attempt, &node)
            }
        })
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_nexus_MatterPairingStore_nativeNodes(
    env: JNIEnv,
    _: JClass,
    handle: jlong,
) -> jobjectArray {
    invoke(env, |env| {
        let nodes = with_store(handle, PairingStore::paired_nodes)?;
        let class = env
            .find_class("java/lang/String")
            .map_err(|_| "JVM String class unavailable")?;
        let array = env
            .new_object_array(nodes.len() as i32, class, JObject::null())
            .map_err(|_| "JVM catalogue allocation failed")?;
        for (index, node) in nodes.into_iter().enumerate() {
            let value = env
                .new_string(node.to_string())
                .map_err(|_| "JVM node allocation failed")?;
            env.set_object_array_element(&array, index as i32, &value)
                .map_err(|_| "JVM catalogue write failed")?;
            env.delete_local_ref(value)
                .map_err(|_| "JVM local reference failure")?;
        }
        Ok(array.into_raw())
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_nexus_MatterPairingStore_nativeState(
    env: JNIEnv,
    _: JClass,
    handle: jlong,
    node: JString,
) -> jstring {
    invoke(env, |env| {
        let node = string(env, node)?;
        let state = with_store(handle, |store| store.state(&node))?;
        match state {
            Some(state) => env
                .new_string(state)
                .map(|value| value.into_raw())
                .map_err(|_| "JVM state allocation failed".into()),
            None => Ok(std::ptr::null_mut()),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_nexus_MatterPairingStore_nativeRevoke(
    env: JNIEnv,
    _: JClass,
    handle: jlong,
    node: JString,
) {
    invoke(env, |env| {
        let node = string(env, node)?;
        with_store(handle, |store| store.revoke(&node))
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_nexus_MatterPairingStore_nativeClose(
    env: JNIEnv,
    _: JClass,
    handle: jlong,
) {
    invoke(env, |_| {
        stores()
            .lock()
            .map_err(|_| "Pairing registry unavailable")?
            .remove(&handle);
        Ok(())
    })
}
