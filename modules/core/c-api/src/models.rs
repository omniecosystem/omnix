// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::{result, utf8, OmnixModel};
use omnix_core::{CoreError, LocalModelOptions, LocalModels};
use std::ffi::{c_char, CString};
use std::path::Path;
use std::ptr::null_mut;

pub struct OmnixModelPool(LocalModels);

#[no_mangle]
pub extern "C" fn omnix_model_pool_new() -> *mut OmnixModelPool {
    Box::into_raw(Box::new(OmnixModelPool(LocalModels::default())))
}

/// # Safety
/// Close a live pool once, after all operations using its pointer return.
#[no_mangle]
pub unsafe extern "C" fn omnix_model_pool_close(pool: *mut OmnixModelPool) {
    if !pool.is_null() {
        drop(unsafe { Box::from_raw(pool) });
    }
}

/// # Safety
/// Supply a live pool and a writable or null error slot.
#[no_mangle]
pub unsafe extern "C" fn omnix_model_pool_count(
    pool: *const OmnixModelPool,
    error: *mut *mut c_char,
) -> usize {
    result(unsafe { error.as_mut() }, usize::MAX, || {
        let pool = unsafe { pool.as_ref() }.ok_or(CoreError::InvalidRequest)?;
        pool.0.shared_count()
    })
}

/// # Safety
/// Supply a live pool, valid UTF-8 paths and a writable or null error slot.
#[no_mangle]
pub unsafe extern "C" fn omnix_model_pool_open(
    pool: *const OmnixModelPool,
    path: *const c_char,
    cache_dir: *const c_char,
    context_tokens: u32,
    images: bool,
    audio: bool,
    error: *mut *mut c_char,
) -> *mut OmnixModel {
    let Some(pool) = (unsafe { pool.as_ref() }) else {
        return result(unsafe { error.as_mut() }, null_mut(), || {
            Err(CoreError::InvalidRequest)
        });
    };
    unsafe {
        omnix_model_open_configured(
            pool,
            std::ptr::null(),
            path,
            cache_dir,
            context_tokens,
            images,
            audio,
            error,
        )
    }
}

/// # Safety
/// Supply valid UTF-8 paths and a writable or null error slot.
#[no_mangle]
pub unsafe extern "C" fn omnix_model_open(
    path: *const c_char,
    cache_dir: *const c_char,
    context_tokens: u32,
    images: bool,
    audio: bool,
    error: *mut *mut c_char,
) -> *mut OmnixModel {
    unsafe {
        omnix_model_open_configured(
            std::ptr::null(),
            std::ptr::null(),
            path,
            cache_dir,
            context_tokens,
            images,
            audio,
            error,
        )
    }
}

/// # Safety
/// Paths must be valid UTF-8 strings. Pass a live pool or null and a writable
/// error slot or null. A non-null library must be trusted by the host, including
/// its dependencies, and implement the pinned LiteRT-LM ABI.
#[no_mangle]
pub unsafe extern "C" fn omnix_model_open_configured(
    pool: *const OmnixModelPool,
    library: *const c_char,
    path: *const c_char,
    cache_dir: *const c_char,
    context_tokens: u32,
    images: bool,
    audio: bool,
    error: *mut *mut c_char,
) -> *mut OmnixModel {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let path = Path::new(unsafe { utf8(path)? });
        let pool = unsafe { pool.as_ref() };
        let options = LocalModelOptions {
            context_tokens,
            images,
            audio,
            cache_directory: if cache_dir.is_null() {
                None
            } else {
                Some(Path::new(unsafe { utf8(cache_dir)? }).to_owned())
            },
            shared: pool.is_some(),
        };
        let independent;
        let models = match pool {
            Some(pool) => &pool.0,
            None => {
                independent = LocalModels::default();
                &independent
            }
        };
        let model = if library.is_null() {
            models.load(path, options)?
        } else {
            let library = Path::new(unsafe { utf8(library)? });
            if !library.is_absolute() {
                return Err(CoreError::InvalidRequest);
            }
            unsafe { models.load_with_library(path, options, library)? }
        };
        Ok(Box::into_raw(Box::new(OmnixModel(model))))
    })
}

/// # Safety
/// The model must be live and exclusively accessed. Free the result with omnix_string_free.
#[no_mangle]
pub unsafe extern "C" fn omnix_model_provider_id(
    model: *const OmnixModel,
    error: *mut *mut c_char,
) -> *mut c_char {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let model = unsafe { model.as_ref() }.ok_or(CoreError::InvalidRequest)?;
        CString::new(model.0.provider_id())
            .map(CString::into_raw)
            .map_err(|_| CoreError::InvalidProvider)
    })
}

/// # Safety
/// Release each live model handle once after its operations return.
#[no_mangle]
pub unsafe extern "C" fn omnix_model_close(model: *mut OmnixModel) {
    if !model.is_null() {
        drop(unsafe { Box::from_raw(model) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null;

    #[test]
    fn configured_open_rejects_relative_libraries_before_model_access() {
        let mut error = null_mut();
        // SAFETY: both inputs are static C strings. A relative library path
        // must be rejected before opening the model or loading any code.
        unsafe {
            let model = omnix_model_open_configured(
                null(),
                c"untrusted.dll".as_ptr(),
                c"missing.litertlm".as_ptr(),
                null(),
                2048,
                false,
                false,
                &mut error,
            );
            assert!(model.is_null());
            assert!(!error.is_null());
            assert_eq!(crate::omnix_error_code(error), 1);
            crate::omnix_string_free(error);
        }
    }

    #[test]
    fn pool_counts_engines_and_rejects_missing_handles() {
        let pool = omnix_model_pool_new();
        // SAFETY: the pool remains live until the last call and null handles
        // exercise the public ABI error paths.
        unsafe {
            assert_eq!(omnix_model_pool_count(pool, null_mut()), 0);
            assert_eq!(omnix_model_pool_count(null(), null_mut()), usize::MAX);
            assert!(
                omnix_model_pool_open(pool, null(), null(), 2048, false, false, null_mut())
                    .is_null()
            );
            assert_eq!(omnix_model_pool_count(pool, null_mut()), 0);
            omnix_model_pool_close(pool);
        }
    }
}
