// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::*;

use std::sync::atomic::{AtomicUsize, Ordering};

static DELETED: AtomicUsize = AtomicUsize::new(0);
#[test]
fn media_serialization_keeps_order_and_encoded_content_for_replay() {
    let input = CoreMessage {
        parts: vec![
            MessagePart::Text("describe ".into()),
            MessagePart::Image(vec![1, 2, 3]),
            MessagePart::Text(" then listen ".into()),
            MessagePart::Audio(vec![4, 5, 6]),
        ],
    };
    let encoded = encode_input(&input);
    assert_eq!(encoded["content"][0]["text"], "describe ");
    assert_eq!(encoded["content"][1]["type"], "image");
    assert_eq!(encoded["content"][1]["blob"], "AQID");
    assert_eq!(encoded["content"][2]["text"], " then listen ");
    assert_eq!(encoded["content"][3]["blob"], "BAUG");
    let mut chat = ChatState {
        live: None,
        options: ConversationOptions {
            thinking: false,
            system_prompt: None,
            max_output_tokens: 8,
            sampling: None,
        },
        history: vec![],
        stopped: true,
        history_bytes: 0,
        tools: vec![],
        tools_enabled: true,
        pending: vec![],
        compaction: false,
    };
    chat.record(encoded.clone(), "answer");
    assert_eq!(chat.history[0], encoded);
    assert_eq!(chat.history[1]["role"], "assistant");
    assert!(chat.history_bytes > 0);
    chat.history_bytes = 64 * 1024 * 1024;
    assert!(chat.admit(&encoded).is_err());
}

#[test]
fn encoder_backends_are_disabled_unless_explicitly_requested() {
    let text = [InputModality::Text].into();
    assert!(encoder_backend(&text, InputModality::Image).is_null());
    assert!(encoder_backend(&text, InputModality::Audio).is_null());
    let media = [
        InputModality::Text,
        InputModality::Image,
        InputModality::Audio,
    ]
    .into();
    assert_eq!(
        unsafe { CStr::from_ptr(encoder_backend(&media, InputModality::Image)) }.to_bytes(),
        b"cpu"
    );
    assert_eq!(
        unsafe { CStr::from_ptr(encoder_backend(&media, InputModality::Audio)) }.to_bytes(),
        b"cpu"
    );
}
#[test]
fn model_encoders_follow_the_request_not_all_provider_capabilities() {
    let descriptor = ProviderDescriptor {
        id: "media".into(),
        priority: 0,
        formats: [ModelFormat::LiteRtLm].into(),
        platforms: [TargetPlatform::Android].into(),
        input_modalities: [
            InputModality::Text,
            InputModality::Image,
            InputModality::Audio,
        ]
        .into(),
        thinking: false,
        tools: false,
    };
    let mut request = ModelRequest {
        format: ModelFormat::LiteRtLm,
        platform: TargetPlatform::Android,
        input_modalities: [InputModality::Text].into(),
        thinking: false,
        tools: false,
        preferred_provider: None,
    };
    assert!(descriptor.supports(&request));
    assert!(encoder_backend(&model_modalities(&request), InputModality::Audio).is_null());
    request.input_modalities.insert(InputModality::Audio);
    assert!(descriptor.supports(&request));
    assert!(!encoder_backend(&model_modalities(&request), InputModality::Audio).is_null());
    assert!(encoder_backend(&model_modalities(&request), InputModality::Image).is_null());
}
#[test]
fn bounds_logical_conversations_and_validates_limits() {
    let options = ConversationOptions {
        thinking: false,
        system_prompt: None,
        max_output_tokens: 128,
        sampling: None,
    };
    assert_eq!(validate_open(0, 2048, &options), Ok(()));
    assert_eq!(
        validate_open(16, 2048, &options),
        Err(failure("conversation-count-limit"))
    );
    assert_eq!(validate_open(1, 2048, &options), Ok(()));
    assert_eq!(
        validate_open(0, 64, &options),
        Err(CoreError::InvalidRequest)
    );
}
unsafe extern "C" fn delete_test_resource(pointer: *mut u8) {
    drop(Box::from_raw(pointer));
    DELETED.fetch_add(1, Ordering::SeqCst);
}
#[test]
fn handoff_releases_only_other_native_handles_and_preserves_owned_history() {
    unsafe extern "C" fn delete(pointer: *mut ffi::LiteRtLmConversation) {
        drop(Box::from_raw(pointer.cast::<u8>()));
    }
    let mut chats = BTreeMap::new();
    for id in [1, 2] {
        chats.insert(
            id,
            ChatState {
                live: Some(
                    Resource::new(Box::into_raw(Box::new(0u8)).cast(), delete, "test").unwrap(),
                ),
                options: ConversationOptions {
                    thinking: false,
                    system_prompt: Some(format!("system-{id}")),
                    max_output_tokens: 16,
                    sampling: None,
                },
                history: vec![encode_input(&CoreMessage::text(format!("private-{id}")))],
                stopped: false,
                history_bytes: 10,
                tools: vec![],
                tools_enabled: true,
                pending: vec![],
                compaction: false,
            },
        );
    }
    suspend_other_chats(&mut chats, 2);
    assert!(chats[&1].live.is_none());
    assert!(chats[&2].live.is_some());
    assert_eq!(chats[&1].history[0]["content"][0]["text"], "private-1");
    assert_eq!(chats[&2].options.system_prompt.as_deref(), Some("system-2"));
    suspend_other_chats(&mut chats, 1);
    assert!(chats.values().all(|chat| chat.live.is_none()));
    assert_eq!(chats[&2].history[0]["content"][0]["text"], "private-2");
}
#[test]
fn native_guard_deletes_once_and_rejects_null_without_deleting() {
    assert!(Resource::new(ptr::null_mut(), delete_test_resource, "null").is_err());
    assert_eq!(DELETED.load(Ordering::SeqCst), 0);
    let resource = Resource::new(
        Box::into_raw(Box::new(1u8)).cast(),
        delete_test_resource,
        "allocation",
    )
    .unwrap();
    drop(resource);
    assert_eq!(DELETED.load(Ordering::SeqCst), 1);
}

#[test]
fn library_validation_rejects_relative_paths_and_unbounded_context() {
    for tokens in [0, 127, u32::MAX] {
        assert!(matches!(
            unsafe { LiteRtLmProvider::from_library(Path::new("runtime.dll"), tokens) },
            Err(CoreError::InvalidRequest)
        ));
    }
}
#[test]
fn kernel_batch_is_optional_validated_and_applied_without_native_engine() {
    unsafe extern "C" fn set(settings: *mut ffi::LiteRtLmEngineSettings, size: i32) {
        *settings.cast::<i32>() = size;
    }
    let mut observed = 0i32;
    let settings = (&mut observed as *mut i32).cast();
    unsafe {
        configure_kernel_batch(None, settings, None).unwrap();
        assert!(configure_kernel_batch(None, settings, Some(2)).is_err());
        for invalid in [0, u32::MAX] {
            assert!(configure_kernel_batch(Some(set), settings, Some(invalid)).is_err());
        }
        assert_eq!(observed, 0);
        configure_kernel_batch(Some(set), settings, Some(2)).unwrap();
        assert_eq!(observed, 2);
    }
    let provider = LiteRtLmProvider::from_bundled(2048).unwrap();
    assert!(provider.kernel_batch_size.is_none());
    assert!(provider.with_kernel_batch_size(None).is_ok());
    let provider = LiteRtLmProvider::from_bundled(2048).unwrap();
    assert!(provider.with_kernel_batch_size(Some(2)).is_err()); // CPU never accepts a GPU hint.
}
#[test]
fn preserves_text_boundaries_without_inserting_newlines() {
    assert_eq!(parse_reply(r#"{"role":"assistant","content":[{"type":"text","text":"hello "},{"type":"text","text":"world"}]}"#).unwrap(), "hello world");
}
#[test]
fn cpu_context_has_a_safe_minimum_without_reducing_larger_requests() {
    let artifact = LiteRtLmProvider::bundled_library_path().unwrap();
    for (requested, expected) in [(128, 1024), (1024, 1024), (4096, 4096)] {
        let provider = unsafe { LiteRtLmProvider::from_library(&artifact, requested) }.unwrap();
        assert_eq!(provider.context_tokens, expected);
        assert!(provider.cache_directory.is_none());
    }
}

#[test]
fn prefill_extension_is_explicit_and_old_bundles_remain_usable() {
    let provider = LiteRtLmProvider::from_bundled(2048).unwrap();
    assert!(!provider.api.2);
    let has_extension = provider.api.1.is_some();
    let provider = provider.with_prefill_on_init(false).unwrap();
    assert!(!provider.api.2);
    let result = provider.with_prefill_on_init(true);
    if has_extension {
        assert!(result.unwrap().api.2);
    } else {
        assert!(
            matches!(result, Err(CoreError::BackendFailure(message)) if message == "prefill-on-init-unsupported:litertlm")
        );
    }
}

#[test]
fn speculative_decoding_is_opt_in_and_missing_symbols_fail_explicitly() {
    let mut provider = LiteRtLmProvider::from_bundled(2048).unwrap();
    assert_eq!(provider.speculative_decoding, None);
    provider.api = Arc::new(Api(
        provider.api.0.clone(),
        provider.api.1,
        false,
        None,
        false,
        None,
        None,
        None,
    ));
    let provider = provider.with_speculative_decoding(None).unwrap();
    for enabled in [true, false] {
        let provider = LiteRtLmProvider {
            api: provider.api.clone(),
            descriptor: provider.descriptor.clone(),
            context_tokens: 2048,
            cache_directory: None,
            backend: LiteRtLmBackend::Cpu,
            dispatch_directory: None,
            speculative_decoding: None,
            kernel_batch_size: None,
        };
        assert!(matches!(provider.with_speculative_decoding(Some(enabled)),
            Err(CoreError::BackendFailure(code)) if code == "speculative-decoding-unsupported:litertlm"));
    }
}

#[test]
fn performance_diagnostics_require_explicit_opt_in_and_exports() {
    let mut provider = LiteRtLmProvider::from_bundled(2048).unwrap();
    assert!(!provider.api.5.is_some_and(|value| value.enabled));
    provider.api = Arc::new(Api(
        provider.api.0.clone(),
        provider.api.1,
        provider.api.2,
        provider.api.3,
        provider.api.4,
        None,
        None,
        None,
    ));
    let provider = provider.with_performance_diagnostics(false).unwrap();
    assert!(
        matches!(provider.with_performance_diagnostics(true), Err(CoreError::BackendFailure(code)) if code == "performance-diagnostics-unsupported:litertlm")
    );
}

#[test]
fn model_without_mtp_is_rejected_before_engine_creation() {
    unsafe extern "C" fn set(settings: *mut ffi::LiteRtLmEngineSettings, enabled: bool) {
        *settings.cast::<bool>() = enabled;
    }
    unsafe extern "C" fn load(_: *const std::ffi::c_char) -> *mut std::ffi::c_void {
        Box::into_raw(Box::new(false)).cast()
    }
    unsafe extern "C" fn delete(info: *mut std::ffi::c_void) {
        drop(Box::from_raw(info.cast::<bool>()));
    }
    unsafe extern "C" fn supports(info: *mut std::ffi::c_void) -> bool {
        *info.cast::<bool>()
    }
    let mut provider = LiteRtLmProvider::from_bundled(2048).unwrap();
    provider.api = Arc::new(Api(
        provider.api.0.clone(),
        provider.api.1,
        false,
        Some(SpeculativeApi {
            set,
            load,
            delete,
            supports,
        }),
        false,
        None,
        None,
        None,
    ));
    let provider = provider.with_speculative_decoding(Some(true)).unwrap();
    let mut selected = false;
    for enabled in [true, false] {
        unsafe {
            configure_speculation(
                &provider.api,
                (&mut selected as *mut bool).cast(),
                Some(enabled),
            )
            .unwrap();
        }
        assert_eq!(selected, enabled);
    }
    unsafe {
        configure_speculation(&provider.api, std::ptr::null_mut(), None).unwrap();
    }
    let path = std::env::current_exe().unwrap();
    assert!(!provider.supports_speculative_decoding(&path).unwrap());
    let request = ModelRequest {
        format: ModelFormat::LiteRtLm,
        platform: current_platform().unwrap(),
        input_modalities: [InputModality::Text].into(),
        thinking: false,
        tools: false,
        preferred_provider: None,
    };
    assert!(matches!(provider.load(&request, &path),
        Err(CoreError::BackendFailure(code)) if code == "speculative-decoding-model-unsupported"));
    assert!(matches!(
        provider.supports_speculative_decoding(Path::new("relative.litertlm")),
        Err(CoreError::InvalidModelPath)
    ));
}

#[test]
fn cache_paths_must_be_existing_absolute_directories() {
    let artifact = std::env::current_exe().unwrap();
    let directory = artifact.parent().unwrap();
    assert_eq!(
        cache_directory(directory).unwrap().to_str().unwrap(),
        directory.to_str().unwrap()
    );
    assert!(cache_directory(Path::new("cache")).is_err());
    assert!(cache_directory(&artifact).is_err());
    assert!(cache_directory(&directory.join("omnix-cache-missing-test-directory")).is_err());
    let provider = LiteRtLmProvider::from_bundled(2048).unwrap();
    assert!(provider
        .with_cache_directory(directory)
        .unwrap()
        .cache_directory
        .is_some());
}
#[test]
fn refuses_unexpected_payloads_without_leaking_them() {
    for json in [
        "secret prompt",
        r#"{"role":"user"}"#,
        r#"{"role":"assistant","content":[]}"#,
        r#"{"role":"assistant","content":[{"type":"tool_call","text":"secret"}]}"#,
    ] {
        let error = parse_reply(json).unwrap_err().to_string();
        assert!(!error.contains("secret"));
    }
}
#[test]
fn allows_empty_stream_deltas_but_rejects_empty_final_answers() {
    let json = r#"{"role":"assistant","content":[]}"#;
    assert_eq!(parse_reply_inner(json, true), Ok(String::new()));
    assert_eq!(parse_reply(json), Err(failure("response-empty")));
}
#[test]
fn serializes_unicode_quotes_and_nuls_as_text() {
    let encoded = message("user", "héllo \"\0\n");
    let value: serde_json::Value = serde_json::from_str(encoded.to_str().unwrap()).unwrap();
    assert_eq!(value["content"][0]["text"], "héllo \"\0\n");
}
