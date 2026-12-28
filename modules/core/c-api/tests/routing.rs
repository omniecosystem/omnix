// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(
    windows,
    target_os = "android",
    all(target_vendor = "apple", target_arch = "aarch64")
))]

use omnix_core_c::{omnix_model_open, omnix_string_free};
use std::ffi::{CStr, CString};
use std::ptr::{null, null_mut};

#[test]
fn model_open_routes_by_header_before_attempting_inference() {
    let dir = std::env::temp_dir().join(format!("omnix-c-routing-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("misleading.litertlm");
    let path = CString::new(file.to_str().unwrap()).unwrap();
    let rejected = |bytes: &[u8], images: bool, expected: &str| {
        std::fs::write(&file, bytes).unwrap();
        let mut error = null_mut();
        // The path stays alive throughout open. The error belongs to the caller.
        unsafe {
            let model = omnix_model_open(path.as_ptr(), null(), 2048, images, false, &mut error);
            assert!(model.is_null());
            assert!(!error.is_null());
            let message = CStr::from_ptr(error).to_string_lossy().into_owned();
            omnix_string_free(error);
            assert!(message.contains(expected), "{message}");
        }
    };
    rejected(b"invalid!", false, "model-format-unknown");
    rejected(b"GGUF\x02\0\0\0", false, "gguf-version-unsupported");
    rejected(b"GGUF\x03\0\0\0", true, "GGUF media");
    #[cfg(not(feature = "llamacpp"))]
    rejected(b"GGUF\x03\0\0\0", false, "GGUF runtime is not compiled");
    #[cfg(all(windows, feature = "llamacpp"))]
    rejected(b"GGUF\x03\0\0\0", false, "gguf-load");
    #[cfg(not(feature = "litertlm"))]
    rejected(b"LITERTLM", false, "LiteRT-LM runtime is not enabled");
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
