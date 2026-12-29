// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::{result, utf8, OmnixConversation, OmnixSampling};
use omnix_core::{conversation::snapshot, CoreError, SamplingOptions};
use std::ffi::{c_char, CString};
use std::ptr::null_mut;

pub(super) fn sampling(
    value: Option<&OmnixSampling>,
) -> Result<Option<SamplingOptions>, CoreError> {
    value
        .map(|s| {
            let options = SamplingOptions {
                temperature: s.temperature,
                top_k: s.top_k,
                top_p: s.top_p,
                seed: s.seed,
            };
            options.validate()?;
            Ok(options)
        })
        .transpose()
}

/// # Safety
/// Use an exclusive live conversation and a writable or null error slot.
/// Free the returned snapshot with omnix_string_free.
#[no_mangle]
pub unsafe extern "C" fn omnix_conversation_export(
    chat: *mut OmnixConversation,
    error: *mut *mut c_char,
) -> *mut c_char {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let chat = unsafe { chat.as_mut() }.ok_or(CoreError::InvalidRequest)?;
        CString::new(snapshot::export(chat.0.as_mut())?)
            .map(CString::into_raw)
            .map_err(|_| CoreError::InvalidRequest)
    })
}

/// # Safety
/// Use an exclusive fresh conversation, a terminated UTF-8 snapshot and a writable or null error slot.
#[no_mangle]
pub unsafe extern "C" fn omnix_conversation_restore(
    chat: *mut OmnixConversation,
    document: *const c_char,
    thinking: i32,
    error: *mut *mut c_char,
) -> i32 {
    result(unsafe { error.as_mut() }, -1, || {
        let chat = unsafe { chat.as_mut() }.ok_or(CoreError::InvalidRequest)?;
        let mode = match thinking {
            -1 => None,
            0 => Some(false),
            1 => Some(true),
            _ => return Err(CoreError::InvalidRequest),
        };
        snapshot::restore(chat.0.as_mut(), unsafe { utf8(document)? }, mode)?;
        Ok(0)
    })
}

/// # Safety
/// Use an exclusive live conversation, readable or null sampler and a writable or null error slot.
#[no_mangle]
pub unsafe extern "C" fn omnix_conversation_reconfigure(
    chat: *mut OmnixConversation,
    output_tokens: u32,
    sampler: *const OmnixSampling,
    error: *mut *mut c_char,
) -> i32 {
    result(unsafe { error.as_mut() }, -1, || {
        let chat = unsafe { chat.as_mut() }.ok_or(CoreError::InvalidRequest)?;
        chat.0
            .reconfigure(output_tokens, sampling(unsafe { sampler.as_ref() })?)?;
        Ok(0)
    })
}

/// # Safety
/// Use an exclusive live conversation and a writable or null error slot.
#[no_mangle]
pub unsafe extern "C" fn omnix_conversation_set_thinking(
    chat: *mut OmnixConversation,
    enabled: bool,
    error: *mut *mut c_char,
) -> i32 {
    result(unsafe { error.as_mut() }, -1, || {
        let chat = unsafe { chat.as_mut() }.ok_or(CoreError::InvalidRequest)?;
        chat.0.set_thinking(enabled)?;
        Ok(0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::omnix_string_free;
    use omnix_core::Conversation;
    use std::ffi::CStr;
    use std::ptr::null;

    struct TextOnly;
    impl Conversation for TextOnly {
        fn send(&mut self, _: &str) -> Result<String, CoreError> {
            unreachable!()
        }
    }

    #[test]
    fn invalid_handles_and_unsupported_thinking_return_owned_errors() {
        let mut chat = OmnixConversation(Box::new(TextOnly));
        let mut error = null_mut();
        // SAFETY: the chat and error slot live for all calls. Null handles are
        // rejected at the boundary. Each returned error is released once.
        unsafe {
            assert!(omnix_conversation_export(null_mut(), &mut error).is_null());
            assert!(!error.is_null());
            omnix_string_free(error);
            error = null_mut();
            assert_eq!(
                omnix_conversation_set_thinking(&mut chat, true, &mut error),
                -1
            );
            assert!(!error.is_null());
            assert!(CStr::from_ptr(error)
                .to_bytes()
                .ends_with(b"thinking-reconfiguration-unsupported"));
            omnix_string_free(error);
            assert_eq!(
                omnix_conversation_restore(&mut chat, null(), -1, null_mut()),
                -1
            );
            assert_eq!(
                omnix_conversation_restore(&mut chat, c"{}".as_ptr(), 2, null_mut()),
                -1
            );
        }
    }
}
