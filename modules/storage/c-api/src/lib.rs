//! Native host access to Omnix's storage engines.
#![deny(unsafe_op_in_unsafe_fn)]
// The public pointer contracts are documented in the C header.
#![allow(clippy::missing_safety_doc)]

#[cfg(feature = "sqlite")]
mod snapshots;
#[cfg(feature = "sqlite")]
mod sqlite;

#[cfg(feature = "sqlite")]
pub use snapshots::*;
#[cfg(feature = "sqlite")]
pub use sqlite::*;

#[cfg(feature = "qdrant")]
mod vector;
#[cfg(feature = "qdrant")]
pub use vector::*;

use std::{
    ffi::{c_char, CStr, CString},
    panic::{catch_unwind, AssertUnwindSafe},
    ptr::null_mut,
};

unsafe fn utf8<'a>(text: *const c_char) -> Result<&'a str, String> {
    if text.is_null() {
        return Err("Missing UTF-8 argument".into());
    }
    unsafe { CStr::from_ptr(text) }
        .to_str()
        .map_err(|_| "Invalid UTF-8 argument".into())
}

// The caller supplies writable, non-aliasing output slots. Initialize them
// before doing work so even a failed request leaves deterministic outputs.
unsafe fn boundary<E: std::fmt::Display>(
    error: *mut *mut c_char,
    status: impl FnOnce(&E) -> i32,
    work: impl FnOnce() -> Result<(), E>,
) -> i32 {
    if !error.is_null() {
        unsafe { error.write(null_mut()) };
    }
    let (code, message) = match catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(())) => return 0,
        Ok(Err(e)) => (status(&e), e.to_string()),
        Err(_) => (-1, "Internal storage failure".to_owned()),
    };
    if !error.is_null() {
        if let Ok(text) = CString::new(message) {
            unsafe { error.write(text.into_raw()) };
        }
    }
    code
}
