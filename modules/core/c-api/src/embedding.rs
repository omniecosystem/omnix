// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Caller-owned vectors. The Rust provider owns preprocessing and normalization.
use super::{result, utf8, OmnixPart};
use omnix_core::{
    embedding::{EmbeddingInput, EmbeddingModel, EmbeddingTask},
    litertlm_embedding::LiteRtLmEmbeddingModel,
    CoreError,
};
use std::ffi::{c_char, CString};
use std::path::Path;
use std::ptr::null_mut;

pub struct OmnixEncoder(Box<dyn EmbeddingModel>);

/// # Safety
/// Provide a trusted immutable EmbeddingGemma 2 bundle at a valid UTF-8 path.
/// The optional error slot must be writable.
#[no_mangle]
pub unsafe extern "C" fn omnix_encoder_open(
    path: *const c_char,
    multimodal: bool,
    error: *mut *mut c_char,
) -> *mut OmnixEncoder {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let path = Path::new(unsafe { utf8(path)? });
        let model = if multimodal {
            LiteRtLmEmbeddingModel::from_bundled_multimodal(path)?
        } else {
            LiteRtLmEmbeddingModel::from_bundled(path)?
        };
        Ok(Box::into_raw(Box::new(OmnixEncoder(Box::new(model)))))
    })
}

/// # Safety
/// Pass a live exclusive handle and writable dimension and optional error slots.
/// Free the returned identifier with omnix_string_free.
#[no_mangle]
pub unsafe extern "C" fn omnix_encoder_profile(
    encoder: *const OmnixEncoder,
    dimension: *mut usize,
    error: *mut *mut c_char,
) -> *mut c_char {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let encoder = unsafe { encoder.as_ref() }.ok_or(CoreError::InvalidRequest)?;
        let dimension = unsafe { dimension.as_mut() }.ok_or(CoreError::InvalidRequest)?;
        let profile = encoder.0.profile();
        let id = CString::new(profile.id.as_str()).map_err(|_| CoreError::InvalidProvider)?;
        *dimension = profile.dimension;
        Ok(id.into_raw())
    })
}

/// # Safety
/// Provide a live exclusive encoder, count readable parts and their valid
/// buffers, capacity writable floats and an optional writable error slot.
/// All buffers must be disjoint and valid until return.
#[no_mangle]
pub unsafe extern "C" fn omnix_encoder_embed(
    encoder: *mut OmnixEncoder,
    task: u32,
    parts: *const OmnixPart,
    count: usize,
    output: *mut f32,
    capacity: usize,
    error: *mut *mut c_char,
) -> i32 {
    result(unsafe { error.as_mut() }, -1, || {
        let encoder = unsafe { encoder.as_mut() }.ok_or(CoreError::InvalidRequest)?;
        let dimension = encoder.0.profile().dimension;
        if output.is_null()
            || capacity < dimension
            || parts.is_null()
            || !(1..=128).contains(&count)
        {
            return Err(CoreError::InvalidRequest);
        }
        let task = match task {
            0 => EmbeddingTask::RetrievalQuery,
            1 => EmbeddingTask::RetrievalDocument,
            _ => return Err(CoreError::InvalidRequest),
        };
        let mut inputs = Vec::with_capacity(count);
        let mut remaining = 64 * 1024 * 1024;
        for part in unsafe { std::slice::from_raw_parts(parts, count) } {
            if part.data.is_null() || part.size == 0 || part.size > remaining {
                return Err(CoreError::InvalidRequest);
            }
            remaining -= part.size;
            let bytes = unsafe { std::slice::from_raw_parts(part.data, part.size) };
            inputs.push(match part.kind {
                0 => EmbeddingInput::Text(
                    std::str::from_utf8(bytes)
                        .map_err(|_| CoreError::InvalidRequest)?
                        .to_owned(),
                ),
                1 => EmbeddingInput::Image(bytes.to_vec()),
                2 => EmbeddingInput::Audio(bytes.to_vec()),
                _ => return Err(CoreError::InvalidRequest),
            });
        }
        let vector = encoder.0.generate_multimodal_embedding(&inputs, task)?;
        if vector.len() != dimension || !vector.iter().all(|v| v.is_finite()) {
            return Err(CoreError::InvalidProvider);
        }
        unsafe { std::ptr::copy_nonoverlapping(vector.as_ptr(), output, dimension) };
        Ok(0)
    })
}

/// # Safety
/// Release a live handle once after all its operations have returned.
#[no_mangle]
pub unsafe extern "C" fn omnix_encoder_close(encoder: *mut OmnixEncoder) {
    if !encoder.is_null() {
        drop(unsafe { Box::from_raw(encoder) });
    }
}
