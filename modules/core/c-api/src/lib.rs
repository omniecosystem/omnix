//! C host bindings for the independent Omnix inference crate.
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(feature = "legacy-knowledge-agent")]
#[path = "../../../agent/c-api/src/knowledge_agent.rs"]
mod knowledge_agent;

mod stream;
pub use stream::{omnix_conversation_send, omnix_conversation_send_on_caller};

use omnix_core::{
    Conversation, ConversationOptions, CoreError, LoadedModel, LocalModelOptions, LocalModels,
    SamplingOptions,
};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

pub struct OmnixModel(Box<dyn LoadedModel>);
pub struct OmnixConversation(Box<dyn Conversation>);
pub struct OmnixCancellation(Arc<AtomicBool>);

impl OmnixModel {
    #[doc(hidden)]
    pub fn loaded_model(&self) -> &dyn LoadedModel {
        self.0.as_ref()
    }
}

impl OmnixCancellation {
    #[doc(hidden)]
    pub fn shared_flag(&self) -> &Arc<AtomicBool> {
        &self.0
    }
}

#[repr(C)]
pub struct OmnixPart {
    kind: u32,
    data: *const u8,
    size: usize,
}

#[repr(C)]
pub struct OmnixSampling {
    temperature: f32,
    top_k: u32,
    top_p: f32,
    seed: u32,
}

#[doc(hidden)]
pub type TextCallback = unsafe extern "C" fn(*mut c_void, *const u8, usize) -> bool;

/// # Safety
/// A non-null pointer must reference a valid C string for the returned lifetime.
#[doc(hidden)]
pub unsafe fn utf8<'a>(text: *const c_char) -> Result<&'a str, CoreError> {
    if text.is_null() {
        return Err(CoreError::InvalidRequest);
    }
    unsafe { CStr::from_ptr(text) }
        .to_str()
        .map_err(|_| CoreError::InvalidRequest)
}

#[doc(hidden)]
pub fn result<T>(
    error: Option<&mut *mut c_char>,
    fallback: T,
    run: impl FnOnce() -> Result<T, CoreError>,
) -> T {
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
        .unwrap_or_else(|_| Err(CoreError::BackendFailure("host-binding-panic".into())));
    if let Some(error) = error {
        *error = match &outcome {
            Ok(_) => null_mut(),
            Err(cause) => CString::new(cause.to_string()).map_or(null_mut(), CString::into_raw),
        };
    }
    outcome.unwrap_or(fallback)
}

#[no_mangle]
pub unsafe extern "C" fn omnix_model_open(
    path: *const c_char,
    cache_dir: *const c_char,
    context_tokens: u32,
    images: bool,
    audio: bool,
    error: *mut *mut c_char,
) -> *mut OmnixModel {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let path = Path::new(unsafe { utf8(path)? });
        let options = LocalModelOptions {
            context_tokens,
            images,
            audio,
            cache_directory: if cache_dir.is_null() {
                None
            } else {
                Some(Path::new(unsafe { utf8(cache_dir)? }).to_owned())
            },
            shared: false,
        };
        let model = LocalModels::default().load(path, options)?;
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

#[no_mangle]
pub unsafe extern "C" fn omnix_model_close(model: *mut OmnixModel) {
    if !model.is_null() {
        drop(unsafe { Box::from_raw(model) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_conversation_open(
    model: *mut OmnixModel,
    system_prompt: *const c_char,
    output_tokens: u32,
    error: *mut *mut c_char,
) -> *mut OmnixConversation {
    unsafe {
        omnix_conversation_open_with_sampling(
            model,
            system_prompt,
            output_tokens,
            std::ptr::null(),
            error,
        )
    }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_conversation_open_with_sampling(
    model: *mut OmnixModel,
    system_prompt: *const c_char,
    output_tokens: u32,
    sampler: *const OmnixSampling,
    error: *mut *mut c_char,
) -> *mut OmnixConversation {
    result(unsafe { error.as_mut() }, null_mut(), || {
        let model = unsafe { model.as_ref() }.ok_or(CoreError::InvalidRequest)?;
        let sampling = unsafe { sampler.as_ref() }.map(|sampler| SamplingOptions {
            temperature: sampler.temperature,
            top_k: sampler.top_k,
            top_p: sampler.top_p,
            seed: sampler.seed,
        });
        if let Some(sampling) = &sampling {
            sampling.validate()?;
        }
        let conversation = model.0.start_conversation(ConversationOptions {
            thinking: false,
            system_prompt: if system_prompt.is_null() {
                None
            } else {
                Some(unsafe { utf8(system_prompt)? }.to_owned())
            },
            max_output_tokens: output_tokens,
            sampling,
        })?;
        Ok(Box::into_raw(Box::new(OmnixConversation(conversation))))
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_conversation_close(conversation: *mut OmnixConversation) {
    if !conversation.is_null() {
        drop(unsafe { Box::from_raw(conversation) });
    }
}

#[no_mangle]
pub extern "C" fn omnix_cancellation_new() -> *mut OmnixCancellation {
    Box::into_raw(Box::new(OmnixCancellation(Arc::new(AtomicBool::new(
        false,
    )))))
}

#[no_mangle]
pub unsafe extern "C" fn omnix_cancel(cancel: *const OmnixCancellation) {
    if let Some(cancel) = unsafe { cancel.as_ref() } {
        cancel.0.store(true, Ordering::Release);
    }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_cancellation_free(cancel: *mut OmnixCancellation) {
    if !cancel.is_null() {
        drop(unsafe { Box::from_raw(cancel) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_string_free(string: *mut c_char) {
    if !string.is_null() {
        drop(unsafe { CString::from_raw(string) });
    }
}
