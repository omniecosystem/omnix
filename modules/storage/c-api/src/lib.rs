//! Native host access to Omnix's SQLite conversation snapshot store.
#![deny(unsafe_op_in_unsafe_fn)]
// The public pointer contracts are documented in the C header.
#![allow(clippy::missing_safety_doc)]

use omnix_storage::ConversationStore;
use std::{
    ffi::{c_char, c_void, CStr, CString},
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
    ptr::null_mut,
};

pub struct Storage(ConversationStore);
type Visit = unsafe extern "C" fn(*mut c_void, *const u8, usize);

unsafe fn utf8<'a>(text: *const c_char) -> Result<&'a str, String> {
    if text.is_null() {
        return Err("Missing UTF-8 argument".into());
    }
    unsafe { CStr::from_ptr(text) }
        .to_str()
        .map_err(|_| "Invalid UTF-8 argument".into())
}

fn run<T>(
    error: *mut *mut c_char,
    fallback: T,
    operation: impl FnOnce() -> Result<T, String>,
) -> T {
    let result = catch_unwind(AssertUnwindSafe(operation))
        .unwrap_or_else(|_| Err("Storage operation failed".into()));
    if let Some(error) = unsafe { error.as_mut() } {
        *error = result
            .as_ref()
            .err()
            .and_then(|message| CString::new(message.as_str()).ok())
            .map_or(null_mut(), CString::into_raw);
    }
    result.unwrap_or(fallback)
}

unsafe fn store<'a>(handle: *mut Storage) -> Result<&'a mut ConversationStore, String> {
    unsafe { handle.as_mut() }
        .map(|storage| &mut storage.0)
        .ok_or_else(|| "Missing conversation store".into())
}

#[no_mangle]
pub unsafe extern "C" fn omnix_storage_open(
    path: *const c_char,
    error: *mut *mut c_char,
) -> *mut Storage {
    run(error, null_mut(), || {
        let path = Path::new(unsafe { utf8(path)? });
        ConversationStore::open(path).map(|store| Box::into_raw(Box::new(Storage(store))))
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_storage_close(handle: *mut Storage, error: *mut *mut c_char) -> i32 {
    run(error, -1, || {
        if !handle.is_null() {
            unsafe { Box::from_raw(handle) }.0.close()?;
        }
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_storage_write(
    handle: *mut Storage,
    snapshot: *const c_char,
    error: *mut *mut c_char,
) -> i32 {
    run(error, -1, || {
        unsafe { store(handle)?.write(utf8(snapshot)?)? };
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_storage_read(
    handle: *mut Storage,
    id: *const c_char,
    visit: Option<Visit>,
    user: *mut c_void,
    error: *mut *mut c_char,
) -> i32 {
    run(error, -1, || {
        let visit = visit.ok_or("Missing snapshot callback")?;
        let Some(snapshot) = (unsafe { store(handle)?.read(utf8(id)?)? }) else {
            return Ok(1);
        };
        unsafe { visit(user, snapshot.as_ptr(), snapshot.len()) };
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_storage_records(
    handle: *mut Storage,
    visit: Option<Visit>,
    user: *mut c_void,
    error: *mut *mut c_char,
) -> i32 {
    run(error, -1, || {
        let visit = visit.ok_or("Missing record callback")?;
        for record in unsafe { store(handle)?.records()? } {
            unsafe { visit(user, record.as_ptr(), record.len()) };
        }
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_storage_delete(
    handle: *mut Storage,
    id: *const c_char,
    error: *mut *mut c_char,
) -> i32 {
    run(error, -1, || {
        unsafe { store(handle)?.delete(utf8(id)?)? };
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_storage_error_free(error: *mut c_char) {
    if !error.is_null() {
        drop(unsafe { CString::from_raw(error) });
    }
}
