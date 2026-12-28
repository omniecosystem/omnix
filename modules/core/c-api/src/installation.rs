// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Explicit acquisition, separate from inference and model pooling.
use super::{result, utf8, OmnixCancellation};
use omnix_core::{installation as store, CoreError};
use std::ffi::{c_char, c_void, CString};
use std::path::Path;
use std::ptr::null_mut;

pub type ProgressCallback = unsafe extern "C" fn(*mut c_void, u32, u64, u64);

fn spec(json: &str) -> Result<store::ModelSpec, CoreError> {
    if json.len() > 4096 {
        return Err(CoreError::InvalidRequest);
    }
    serde_json::from_str(json).map_err(|_| CoreError::InvalidRequest)
}

fn owned(value: String) -> Result<*mut c_char, CoreError> {
    CString::new(value)
        .map(CString::into_raw)
        .map_err(|_| CoreError::InvalidRequest)
}

/// # Safety
/// Supply live UTF-8 strings and cancellation for the full operation. Progress
/// runs synchronously on the caller. Only cancellation may reenter this call.
/// The optional error slot must be writable. Free returned strings with omnix_string_free.
#[no_mangle]
pub unsafe extern "C" fn omnix_install_model(
    root: *const c_char,
    document: *const c_char,
    source: *const c_char,
    network: bool,
    token: *const c_char,
    cancel: *const OmnixCancellation,
    callback: Option<ProgressCallback>,
    user: *mut c_void,
    error: *mut *mut c_char,
) -> *mut c_char {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let root = Path::new(unsafe { utf8(root)? });
        let spec = spec(unsafe { utf8(document)? })?;
        let source = unsafe { utf8(source)? };
        let cancel = unsafe { cancel.as_ref() }.ok_or(CoreError::InvalidRequest)?;
        let token = if token.is_null() {
            None
        } else if network {
            Some(unsafe { utf8(token)? })
        } else {
            return Err(CoreError::InvalidRequest);
        };
        let record = store::install(root, spec, source, network, token, &cancel.0, |progress| {
            if let Some(report) = callback {
                let phase = match progress.phase.as_str() {
                    "transferring" => 0,
                    "verifying" => 1,
                    _ => return,
                };
                unsafe { report(user, phase, progress.received, progress.total) };
            }
        })
        .map_err(CoreError::BackendFailure)?;
        owned(record.path)
    })
}

/// # Safety
/// Supply a valid UTF-8 root and writable or null error slot. Free the result
/// with omnix_string_free.
#[no_mangle]
pub unsafe extern "C" fn omnix_list_models(
    root: *const c_char,
    error: *mut *mut c_char,
) -> *mut c_char {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let records =
            store::list(Path::new(unsafe { utf8(root)? })).map_err(CoreError::BackendFailure)?;
        owned(serde_json::to_string(&records).map_err(|_| CoreError::InvalidRequest)?)
    })
}

/// # Safety
/// Supply valid UTF-8 inputs and writable or null error slot. Release model
/// handles first. Free the returned JSON with omnix_string_free.
#[no_mangle]
pub unsafe extern "C" fn omnix_remove_model(
    root: *const c_char,
    document: *const c_char,
    error: *mut *mut c_char,
) -> *mut c_char {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let host_path = store::remove(
            Path::new(unsafe { utf8(root)? }),
            spec(unsafe { utf8(document)? })?,
        )
        .map_err(CoreError::BackendFailure)?;
        owned(serde_json::to_string(&host_path).map_err(|_| CoreError::InvalidRequest)?)
    })
}

/// # Safety
/// Borrow valid UTF-8 inputs and a live cancellation handle until return.
/// The source must remain immutable while registered. Free returned strings
/// with omnix_string_free. The optional error slot must be writable.
#[no_mangle]
pub unsafe extern "C" fn omnix_adopt_model(
    root: *const c_char,
    document: *const c_char,
    source: *const c_char,
    cancel: *const OmnixCancellation,
    error: *mut *mut c_char,
) -> *mut c_char {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let cancel = unsafe { cancel.as_ref() }.ok_or(CoreError::InvalidRequest)?;
        let model = store::adopt_file(
            Path::new(unsafe { utf8(root)? }),
            spec(unsafe { utf8(document)? })?,
            Path::new(unsafe { utf8(source)? }),
            &cancel.0,
        )
        .map_err(CoreError::BackendFailure)?;
        owned(model.path)
    })
}

/// # Safety
/// Borrow valid UTF-8 inputs. Host may be null for the default scheduler.
/// Supply a writable or null error slot. Free returned JSON with omnix_string_free.
#[no_mangle]
pub unsafe extern "C" fn omnix_reserve_transfer(
    root: *const c_char,
    document: *const c_char,
    host: *const c_char,
    error: *mut *mut c_char,
) -> *mut c_char {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let root = Path::new(unsafe { utf8(root)? });
        let spec = spec(unsafe { utf8(document)? })?;
        let reservation = if host.is_null() {
            store::reserve_transfer(root, spec)
        } else {
            store::reserve_transfer_for_host(root, spec, unsafe { utf8(host)? })
        }
        .map_err(CoreError::BackendFailure)?;
        owned(serde_json::to_string(&reservation).map_err(|_| CoreError::InvalidRequest)?)
    })
}

/// # Safety
/// Borrow valid UTF-8 inputs. Host may be null for the default scheduler.
/// Supply a writable or null error slot. Free returned JSON with omnix_string_free.
#[no_mangle]
pub unsafe extern "C" fn omnix_pending_transfers(
    root: *const c_char,
    host: *const c_char,
    error: *mut *mut c_char,
) -> *mut c_char {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let root = Path::new(unsafe { utf8(root)? });
        let pending = if host.is_null() {
            store::pending_transfers(root)
        } else {
            store::pending_transfers_for_host(root, unsafe { utf8(host)? })
        }
        .map_err(CoreError::BackendFailure)?;
        owned(serde_json::to_string(&pending).map_err(|_| CoreError::InvalidRequest)?)
    })
}

/// # Safety
/// Borrow valid UTF-8 inputs and a live cancellation handle until return.
/// Stop writing the file first. Supply a writable or null error slot.
/// Free the resulting path with omnix_string_free.
#[no_mangle]
pub unsafe extern "C" fn omnix_complete_transfer(
    root: *const c_char,
    id: *const c_char,
    cancel: *const OmnixCancellation,
    error: *mut *mut c_char,
) -> *mut c_char {
    unsafe { complete(root, id, cancel, error, false) }
}

/// # Safety
/// Same lifetimes as omnix_complete_transfer. Free the JSON with omnix_string_free.
#[no_mangle]
pub unsafe extern "C" fn omnix_complete_transfer_record(
    root: *const c_char,
    id: *const c_char,
    cancel: *const OmnixCancellation,
    error: *mut *mut c_char,
) -> *mut c_char {
    unsafe { complete(root, id, cancel, error, true) }
}

unsafe fn complete(
    root: *const c_char,
    id: *const c_char,
    cancel: *const OmnixCancellation,
    error: *mut *mut c_char,
    record: bool,
) -> *mut c_char {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let cancel = unsafe { cancel.as_ref() }.ok_or(CoreError::InvalidRequest)?;
        let model = store::complete_transfer(
            Path::new(unsafe { utf8(root)? }),
            unsafe { utf8(id)? },
            &cancel.0,
        )
        .map_err(CoreError::BackendFailure)?;
        if record {
            owned(serde_json::to_string(&model).map_err(|_| CoreError::InvalidRequest)?)
        } else {
            owned(model.path)
        }
    })
}

/// # Safety
/// Supply borrowed UTF-8 strings and a writable or null error slot.
#[no_mangle]
pub unsafe extern "C" fn omnix_validate_installation(
    root: *const c_char,
    document: *const c_char,
    error: *mut *mut c_char,
) -> i32 {
    result(unsafe { error.as_mut() }, -1, || {
        if !Path::new(unsafe { utf8(root)? }).is_absolute() {
            return Err(CoreError::InvalidModelPath);
        }
        spec(unsafe { utf8(document)? })?
            .validate()
            .map_err(|_| CoreError::InvalidRequest)?;
        Ok(0)
    })
}
