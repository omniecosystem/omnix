// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::{boundary, utf8};
use omnix_storage::QdrantStore;
use std::{
    ffi::{c_char, CString},
    path::Path,
    ptr::null_mut,
};

pub struct Vector(QdrantStore);

#[no_mangle]
pub unsafe extern "C" fn omnix_vector_open(
    path: *const c_char,
    profile: *const c_char,
    out: *mut *mut Vector,
    error: *mut *mut c_char,
) -> i32 {
    let work = || -> Result<(), String> {
        if out.is_null() {
            return Err("Missing vector store output".into());
        }
        unsafe { out.write(null_mut()) };
        let path = Path::new(unsafe { utf8(path)? });
        let profile = serde_json::from_str(unsafe { utf8(profile)? }).map_err(|e| e.to_string())?;
        let store = QdrantStore::open(path, profile)?;
        unsafe { out.write(Box::into_raw(Box::new(Vector(store)))) };
        Ok(())
    };
    unsafe { boundary(error, |_| -2, work) }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_vector_request(
    handle: *mut Vector,
    operation: *const c_char,
    payload: *const c_char,
    out: *mut *mut c_char,
    error: *mut *mut c_char,
) -> i32 {
    let work = || -> Result<(), String> {
        if out.is_null() {
            return Err("Missing vector result output".into());
        }
        unsafe { out.write(null_mut()) };
        let db = unsafe { handle.as_ref() }.ok_or("Missing vector store")?;
        let result =
            db.0.request(unsafe { utf8(operation)? }, unsafe { utf8(payload)? })?;
        let text = CString::new(result).map_err(|_| "Invalid vector result")?;
        unsafe { out.write(text.into_raw()) };
        Ok(())
    };
    unsafe { boundary(error, |_| -3, work) }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_vector_close(handle: *mut Vector, error: *mut *mut c_char) -> i32 {
    let work = || {
        if handle.is_null() {
            return Ok(());
        }
        let store = unsafe { Box::from_raw(handle) };
        store.0.flush()
    };
    unsafe { boundary(error, |_| -4, work) }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_vector_free(text: *mut c_char) {
    if !text.is_null() {
        drop(unsafe { CString::from_raw(text) });
    }
}
