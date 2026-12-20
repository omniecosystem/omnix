// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn worker_close_waits_for_native_owner_teardown() {
    let stopped = Arc::new(AtomicBool::new(false));
    let observed = stopped.clone();
    let (sender, receiver) = mpsc::channel();
    let join = thread::spawn(move || {
        assert!(matches!(receiver.recv().unwrap(), Command::Shutdown));
        observed.store(true, Ordering::SeqCst);
    });
    drop(Worker {
        sender,
        join: Some(join),
        modalities: Default::default(),
        provider_id: "test".into(),
    });
    assert!(stopped.load(Ordering::SeqCst));
}

#[test]
fn stream_failure_preserves_bounded_native_details() {
    assert!(
        matches!(stream_generation_failure(c"native context exhausted"),
        CoreError::BackendFailure(message) if message == "stream-generation-failed: native context exhausted")
    );
    assert!(matches!(stream_generation_failure(c""),
        CoreError::BackendFailure(message) if message == "stream-generation-failed"));
    let long = CString::new("é".repeat(3000)).unwrap();
    assert!(matches!(stream_generation_failure(&long),
        CoreError::BackendFailure(message) if message.chars().count() == "stream-generation-failed: ".len() + 2048));
}
#[test]
fn thinking_transition_preserves_history_and_rejects_unbalanced_context() {
    let mut chat = ChatState {
        live: None,
        options: checkpoint_options(),
        history: completed_tool_history(),
        stopped: false,
        history_bytes: 77,
        tools: vec![tool()],
        tools_enabled: true,
        pending: vec![],
        compaction: false,
    };
    let original = chat.history.clone();
    let changed = thinking_options(&chat, true).unwrap();
    assert!(changed.thinking);
    assert_eq!(changed.system_prompt, chat.options.system_prompt);
    assert_eq!(changed.max_output_tokens, chat.options.max_output_tokens);
    assert_eq!(changed.sampling, chat.options.sampling);
    assert_eq!(chat.history, original);
    assert_eq!(chat.history_bytes, 77);
    chat.pending.push(ToolCall {
        id: "pending".into(),
        name: tool().name,
        arguments: serde_json::json!({}),
    });
    assert!(thinking_options(&chat, true).is_err());
    assert!(thinking_options(&chat, false).is_err());
    chat.pending.clear();
    chat.stopped = true;
    assert!(thinking_options(&chat, true).is_err());
    assert!(!chat.options.thinking);
    assert_eq!(chat.history, original);
}
#[test]
fn explicit_thinking_restore_validates_saved_context_without_relaxing_other_settings() {
    let saved = checkpoint_options();
    let mut future = saved.clone();
    future.thinking = true;
    let snapshot = tool_checkpoint(&completed_tool_history(), &[tool()], &saved);
    assert!(tool_checkpoint_history(&snapshot, &[tool()], &future).is_err());
    let restored = thinking_checkpoint_history(&snapshot, &[tool()], &future).unwrap();
    assert_eq!(
        restored[1]["tool_calls"],
        completed_tool_history()[1]["tool_calls"]
    );
    future.system_prompt = Some("changed".into());
    assert!(thinking_checkpoint_history(&snapshot, &[tool()], &future).is_err());
    future = saved.clone();
    future.max_output_tokens += 1;
    assert!(thinking_checkpoint_history(&snapshot, &[tool()], &future).is_err());
    assert!(thinking_checkpoint_history(&snapshot, &[], &saved).is_err());
    let mut value: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    value["thinking"] = serde_json::json!("false");
    assert!(thinking_checkpoint_history(&value.to_string(), &[tool()], &saved).is_err());
    assert!(!saved.thinking);
}
#[test]
fn tool_stream_reasoning_stays_separate_from_calls_and_visible_content() {
    let mut stream = ToolStreamAccumulator::default();
    assert_eq!(
        stream
            .push_events(r#"{"role":"assistant","reasoning_content":"choose a tool"}"#)
            .unwrap(),
        vec![ConversationDelta::Reasoning("choose a tool".into())]
    );
    let call = serde_json::json!({"role":"assistant","content":[],"tool_calls":[{"type":"function","function":{"name":tool().name,"arguments":{}}}]});
    assert!(stream.push_events(&call.to_string()).unwrap().is_empty());
    let message = stream.message();
    assert_eq!(message["reasoning_content"], "choose a tool");
    assert_eq!(message["content"][0]["text"], "");
    assert_eq!(
        parse_tool_turn(&message, &[tool()], 0).unwrap().calls.len(),
        1
    );
    assert!(ToolStreamAccumulator::default()
        .push_events(r#"{"role":"assistant","reasoning_content":17}"#)
        .is_err());
}

#[test]
fn thinking_checkpoint_configuration_is_explicit_and_old_snapshots_are_disabled() {
    let mut options = checkpoint_options();
    let mut history = completed_tool_history();
    history[1]["reasoning_content"] = serde_json::json!("consider tool");
    options.thinking = true;
    let snapshot = tool_checkpoint(&history, &[tool()], &options);
    assert!(tool_checkpoint_history(&snapshot, &[tool()], &options).is_ok());
    options.thinking = false;
    assert!(tool_checkpoint_history(&snapshot, &[tool()], &options).is_err());
    let mut value: serde_json::Value = serde_json::from_str(&tool_checkpoint(
        &completed_tool_history(),
        &[tool()],
        &options,
    ))
    .unwrap();
    value.as_object_mut().unwrap().remove("thinking");
    assert!(tool_checkpoint_history(&value.to_string(), &[tool()], &options).is_ok());
    value["thinking"] = serde_json::json!("true");
    assert!(tool_checkpoint_history(&value.to_string(), &[tool()], &options).is_err());
}
#[test]
fn content_stream_emits_canonical_channels_without_guessing_or_duplication() {
    let mut stream = ContentStreamAccumulator::default();
    assert_eq!(stream.push(r#"{"role":"assistant","reasoning_content":"Think","channels":{"thought":"duplicate"}}"#).unwrap(),
        vec![ConversationDelta::Reasoning("Think".into())]);
    assert_eq!(stream.push(r#"{"role":"assistant","content":[{"type":"text","text":"<think>literal</think>"}],"reasoning_content":" more"}"#).unwrap(),
        vec![ConversationDelta::Reasoning(" more".into()), ConversationDelta::Text("<think>literal</think>".into())]);
    assert_eq!(
        stream.content,
        ResponseContent {
            text: "<think>literal</think>".into(),
            reasoning: "Think more".into()
        }
    );
}

#[test]
fn content_stream_rejects_invalid_channels_calls_roles_and_total_size() {
    for input in [
        r#"{"role":"assistant","reasoning_content":42}"#,
        r#"{"role":"user","content":[]}"#,
        r#"{"role":"assistant","tool_calls":[{}]}"#,
        r#"{"role":"assistant","content":[{"type":"audio"}]}"#,
        "not JSON",
    ] {
        assert!(ContentStreamAccumulator::default().push(input).is_err());
    }
    let mut stream = ContentStreamAccumulator::default();
    let chunk = r#"{"role":"assistant","content":[]}"#;
    stream
        .push(&(chunk.to_owned() + &" ".repeat(1_048_576 - chunk.len())))
        .unwrap();
    assert!(
        matches!(stream.push(r#"{"role":"assistant","content":[]}"#), Err(CoreError::BackendFailure(code)) if code == "response-size-limit")
    );
}

#[test]
fn content_stream_preserves_delta_boundaries_and_empty_terminal_content() {
    let mut stream = ContentStreamAccumulator::default();
    for text in ["Hello", " ", "world"] {
        let message =
            serde_json::json!({"role":"assistant","content":[{"type":"text","text":text}]});
        assert_eq!(
            stream.push(&message.to_string()).unwrap(),
            vec![ConversationDelta::Text(text.into())]
        );
    }
    assert!(stream
        .push(r#"{"role":"assistant","content":[]}"#)
        .unwrap()
        .is_empty());
    assert_eq!(stream.content.text, "Hello world");
    assert!(stream.content.reasoning.is_empty());
}

#[test]
#[ignore = "requires existing trusted runtime/model/cache paths; no downloads"]
fn real_model_reports_native_structured_reasoning() {
    let library = std::env::var("OMNIX_REASONING_LIBRARY").unwrap();
    let model = CString::new(std::env::var("OMNIX_REASONING_MODEL").unwrap()).unwrap();
    let cache =
        cache_directory(Path::new(&std::env::var("OMNIX_REASONING_CACHE").unwrap())).unwrap();
    unsafe {
        // Probe structured reasoning through the bound official C API
        // and the same event decoder used by conversation streaming.
        let api = Api::shared(Path::new(&library)).unwrap();
        let settings = Resource::new(
            (api.0.litert_lm_engine_settings_create)(
                model.as_ptr(),
                c"cpu".as_ptr(),
                ptr::null(),
                ptr::null(),
            ),
            api.0.litert_lm_engine_settings_delete,
            "probe-settings",
        )
        .unwrap();
        (api.0.litert_lm_engine_settings_set_max_num_tokens)(settings.0, 4096);
        (api.0.litert_lm_engine_settings_set_cache_dir)(settings.0, cache.as_ptr());
        let engine = Resource::new(
            (api.0.litert_lm_engine_create)(settings.0),
            api.0.litert_lm_engine_delete,
            "probe-engine",
        )
        .unwrap();
        let session = Resource::new(
            (api.0.litert_lm_session_config_create)(),
            api.0.litert_lm_session_config_delete,
            "probe-session",
        )
        .unwrap();
        (api.0.litert_lm_session_config_set_max_output_tokens)(session.0, 512);
        let thinking = Resource::new(
            (api.0.litert_lm_thinking_config_create)(),
            api.0.litert_lm_thinking_config_delete,
            "probe-thinking",
        )
        .unwrap();
        (api.0.litert_lm_thinking_config_set_enable_thinking)(thinking.0, true);
        let config = Resource::new(
            (api.0.litert_lm_conversation_config_create)(),
            api.0.litert_lm_conversation_config_delete,
            "probe-config",
        )
        .unwrap();
        (api.0.litert_lm_conversation_config_set_session_config)(config.0, session.0);
        (api.0.litert_lm_conversation_config_set_thinking_config)(config.0, thinking.0);
        let chat = Resource::new(
            (api.0.litert_lm_conversation_create)(engine.0, config.0),
            api.0.litert_lm_conversation_delete,
            "probe-chat",
        )
        .unwrap();
        let events = Arc::new(std::sync::Mutex::new(Vec::new()));
        let delivered = events.clone();
        let mut consumer: Box<dyn FnMut(ConversationDelta) -> bool + Send> =
            Box::new(move |event| {
                delivered.lock().unwrap().push(event);
                true
            });
        let (outcome, response) = stream_input_events(
            &api,
            &chat,
            &encode_input(&CoreMessage::text(
                "What is 17 multiplied by 19? Answer with the number.",
            )),
            &mut consumer,
            &Arc::new(AtomicBool::new(false)),
            true,
        )
        .unwrap();
        assert_eq!(outcome, StreamOutcome::Completed);
        let events = events.lock().unwrap();
        assert!(events
            .iter()
            .any(|event| matches!(event, ConversationDelta::Reasoning(_))));
        assert!(events
            .iter()
            .any(|event| matches!(event, ConversationDelta::Text(_))));
        println!(
            "Native reasoning bytes={}, answer bytes={}",
            response.reasoning.len(),
            response.text.len()
        );
        assert!(
            !response.reasoning.is_empty(),
            "Runtime did not report structured reasoning"
        );
        assert!(
            response.text.contains("323"),
            "Runtime did not produce the expected visible answer"
        );
    }
}

#[test]
fn structured_reasoning_is_separate_and_never_inferred_from_visible_text() {
    let message = serde_json::json!({
        "role": "assistant",
        "content": [{"type":"text","text":"<think>literal example</think> Answer"}],
        "reasoning_content": "Runtime-reported reasoning",
        "channels": {"thought":"Do not duplicate this channel"}
    });
    assert_eq!(
        response_content(&message, false).unwrap(),
        ResponseContent {
            text: "<think>literal example</think> Answer".into(),
            reasoning: "Runtime-reported reasoning".into(),
        }
    );
    assert_eq!(
        parse_reply(&message.to_string()).unwrap(),
        "<think>literal example</think> Answer"
    );
    let plain = serde_json::json!({"content":[{"type":"text","text":"I am thinking aloud"}]});
    assert_eq!(response_content(&plain, false).unwrap().reasoning, "");
}

#[test]
fn reasoning_only_stream_chunks_do_not_become_visible_answers() {
    let message = serde_json::json!({"role":"assistant","content":[],"reasoning_content":"Consider the facts"});
    assert_eq!(
        response_content(&message, false).unwrap().reasoning,
        "Consider the facts"
    );
    assert_eq!(parse_reply_inner(&message.to_string(), true).unwrap(), "");
    assert_eq!(
        parse_reply(&message.to_string()),
        Err(failure("response-empty"))
    );
}

#[test]
fn malformed_or_oversized_reasoning_is_rejected_for_chat_and_tools() {
    for reasoning in [
        serde_json::json!(7),
        serde_json::json!(false),
        serde_json::json!({"text":"invalid"}),
    ] {
        let message = serde_json::json!({"role":"assistant","content":[{"type":"text","text":"Answer"}],"reasoning_content":reasoning});
        assert_eq!(
            response_content(&message, false),
            Err(failure("response-reasoning"))
        );
        assert_eq!(
            parse_tool_turn(&message, &[], 0),
            Err(failure("response-reasoning"))
        );
    }
    let message = serde_json::json!({"content":[],"reasoning_content":"x".repeat(1_048_577)});
    assert_eq!(
        response_content(&message, false),
        Err(failure("response-size-limit"))
    );
}

#[test]
fn context_selection_requires_verified_accounting_and_never_calls_a_policy() {
    struct Never;
    impl working_context::WorkingContextPolicy for Never {
        fn select(
            &self,
            _: &[usize],
            _: usize,
            _: usize,
            _: usize,
        ) -> Result<working_context::WorkingSelection, CoreError> {
            panic!("unsupported accounting must not invoke selection");
        }
    }
    let policy: working_context::SharedContextPolicy = Arc::new(Never);
    assert!(require_context_accounting(Some(&policy))
        .unwrap_err()
        .to_string()
        .contains("context-accounting-unsupported:litertlm"));
    require_context_accounting(None).unwrap();
}
#[test]
fn resident_library_survives_owner_release() {
    use std::sync::atomic::AtomicUsize;
    struct Marker(Arc<AtomicUsize>);
    impl Drop for Marker {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let drops = Arc::new(AtomicUsize::new(0));
    let cache = std::sync::Mutex::new(BTreeMap::new());
    let path = Path::new("trusted-runtime");
    let first = resident_library(&cache, path, || Ok(Marker(drops.clone()))).unwrap();
    let weak = Arc::downgrade(&first);
    drop(first);
    assert_eq!(drops.load(Ordering::SeqCst), 0);
    let second = resident_library(&cache, path, || panic!("must not reload")).unwrap();
    assert!(Arc::ptr_eq(&weak.upgrade().unwrap(), &second));
    drop(second);
    drop(cache);
    assert_eq!(drops.load(Ordering::SeqCst), 1);
}
#[test]
fn resident_library_failed_load_is_retryable_and_paths_are_bounded() {
    let cache = std::sync::Mutex::new(BTreeMap::new());
    let path = Path::new("failed-runtime");
    assert!(resident_library::<u8>(&cache, path, || Err(failure("load-failed"))).is_err());
    assert!(cache.lock().unwrap().is_empty());
    assert_eq!(*resident_library(&cache, path, || Ok(1)).unwrap(), 1);
    for name in ["second", "third", "fourth"] {
        resident_library(&cache, Path::new(name), || Ok(2)).unwrap();
    }
    assert!(resident_library(&cache, Path::new("fifth"), || panic!(
        "must reject before loading"
    ))
    .is_err());
    assert_eq!(
        *resident_library(&cache, path, || panic!("existing remains usable")).unwrap(),
        1
    );
}
