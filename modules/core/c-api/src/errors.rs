// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Preserve the original char ** ABI. Metadata belongs to each outstanding
//! error allocation, so another call or isolate cannot overwrite its code.
use omnix_core::CoreError;
use std::collections::BTreeMap;
use std::ffi::{c_char, CString};
use std::sync::{Mutex, MutexGuard};

static ERRORS: Mutex<BTreeMap<usize, u32>> = Mutex::new(BTreeMap::new());

fn errors() -> MutexGuard<'static, BTreeMap<usize, u32>> {
    ERRORS.lock().unwrap_or_else(|poison| poison.into_inner())
}

pub(super) fn allocate(cause: &CoreError) -> *mut c_char {
    let code = match cause {
        CoreError::InvalidRequest => 1,
        CoreError::InvalidModelPath => 2,
        CoreError::InvalidProvider => 3,
        CoreError::DuplicateProvider => 4,
        CoreError::NoCompatibleProvider => 5,
        CoreError::PreferredProviderUnavailable => 6,
        CoreError::BackendFailure(_) => 7,
    };
    let message = CString::new(cause.to_string())
        .unwrap_or_else(|_| c"Core operation failed".to_owned())
        .into_raw();
    errors().insert(message as usize, code);
    message
}

pub(super) fn forget(message: *const c_char) {
    errors().remove(&(message as usize));
}

/// Obtain the category for an original, unreleased error pointer. Zero for null.
#[no_mangle]
pub extern "C" fn omnix_error_code(message: *const c_char) -> u32 {
    errors().get(&(message as usize)).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_errors_survive_intervening_calls() {
        let first = allocate(&CoreError::NoCompatibleProvider);
        let second = allocate(&CoreError::InvalidModelPath);
        assert_eq!(omnix_error_code(first), 5);
        assert_eq!(omnix_error_code(second), 2);
        assert_eq!(omnix_error_code(std::ptr::null()), 0);
        // SAFETY: each allocation belongs to this test and is released once.
        unsafe {
            crate::omnix_string_free(first);
            assert_eq!(omnix_error_code(second), 2);
            crate::omnix_string_free(second);
        }
    }
}
