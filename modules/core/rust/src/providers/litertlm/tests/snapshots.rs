// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::*;

pub(super) fn checkpoint_options() -> ConversationOptions {
    ConversationOptions {
        thinking: false,
        system_prompt: Some("Host instructions".into()),
        max_output_tokens: 128,
        sampling: None,
    }
}
#[test]
fn initial_tool_open_can_explicitly_defer_without_generating() {
    let (sender, receiver) = mpsc::channel();
    let join = thread::spawn(move || {
        for expected_deferred in [false, true] {
            match receiver.recv().unwrap() {
                Command::Open(options, tools, preparation, reply) => {
                    assert_eq!(
                        matches!(preparation, OpenPreparation::OnRestoreOrSend),
                        expected_deferred
                    );
                    assert_eq!(options.system_prompt, checkpoint_options().system_prompt);
                    assert_eq!(tools.len(), 1);
                    reply.send(Ok(1)).unwrap();
                }
                _ => panic!("only open is expected"),
            }
            assert!(matches!(receiver.recv().unwrap(), Command::Close(1)));
        }
        assert!(matches!(receiver.recv().unwrap(), Command::Shutdown));
    });
    let model = Model(Arc::new(Worker {
        sender,
        join: Some(join),
        modalities: BTreeSet::from([InputModality::Text]),
        provider_id: "test".into(),
    }));
    drop(
        model
            .start_tool_conversation(checkpoint_options(), vec![tool()])
            .unwrap(),
    );
    drop(
        model
            .start_tool_conversation_for_restore(checkpoint_options(), vec![tool()])
            .unwrap(),
    );
    drop(model);
}
#[test]
fn tool_restart_defers_native_preparation_and_preserves_configuration() {
    let (sender, receiver) = mpsc::channel();
    let join = thread::spawn(move || {
        while let Ok(command) = receiver.recv() {
            match command {
                Command::Open(options, tools, preparation, reply) => {
                    assert!(matches!(preparation, OpenPreparation::OnRestoreOrSend));
                    assert_eq!(options.system_prompt.as_deref(), Some("Host instructions"));
                    assert_eq!(options.max_output_tokens, 128);
                    assert!(!options.thinking);
                    assert_eq!(tools.len(), 1);
                    assert_eq!(tools[0].name, tool().name);
                    reply.send(Ok(2)).unwrap();
                }
                Command::Compaction(2, enabled, reply) => {
                    assert!(enabled);
                    reply.send(Ok(())).unwrap();
                }
                Command::Close(_) => {}
                Command::Shutdown => break,
                _ => panic!("restart must not restore, generate or execute a tool"),
            }
        }
    });
    let worker = Arc::new(Worker {
        sender,
        join: Some(join),
        modalities: BTreeSet::from([
            InputModality::Text,
            InputModality::Image,
            InputModality::Audio,
        ]),
        provider_id: "test".into(),
    });
    let mut old = ToolChat(
        Chat {
            worker: worker.clone(),
            id: 1,
        },
        checkpoint_options(),
        vec![tool()],
        true,
    );
    let fresh = old.restart().unwrap();
    assert_eq!(Arc::strong_count(&worker), 3);
    drop(fresh);
    drop(old);
    drop(worker);
}
#[test]
fn restoring_context_prepares_native_conversation_without_a_generation_request() {
    use std::cell::{Cell, RefCell};
    thread_local! {
        static CREATES: Cell<usize> = const { Cell::new(0) };
        static MESSAGES: RefCell<Option<serde_json::Value>> = const { RefCell::new(None) };
        static PREFILLS: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
        static THINKING_CONTEXT: RefCell<Vec<serde_json::Value>> = const { RefCell::new(Vec::new()) };
    }
    unsafe extern "C" fn create<T>() -> *mut T {
        Box::into_raw(Box::new(0u8)).cast()
    }
    unsafe extern "C" fn delete<T>(p: *mut T) {
        drop(Box::from_raw(p.cast::<u8>()));
    }
    unsafe extern "C" fn set_int<T>(_: *mut T, _: i32) {}
    unsafe extern "C" fn set_bool<T>(_: *mut T, _: bool) {}
    unsafe extern "C" fn set_prefill(_: *mut ffi::LiteRtLmConversationConfig, value: bool) {
        PREFILLS.with(|values| values.borrow_mut().push(value));
    }
    unsafe extern "C" fn set_pointer<T, U>(_: *mut T, _: *const U) {}
    unsafe extern "C" fn set_string<T>(_: *mut T, _: *const std::ffi::c_char) {}
    unsafe extern "C" fn extra_context(
        _: *mut ffi::LiteRtLmConversationConfig,
        text: *const std::ffi::c_char,
    ) {
        let context = serde_json::from_str(CStr::from_ptr(text).to_str().unwrap()).unwrap();
        THINKING_CONTEXT.with(|values| values.borrow_mut().push(context));
    }
    unsafe extern "C" fn messages(
        _: *mut ffi::LiteRtLmConversationConfig,
        text: *const std::ffi::c_char,
    ) {
        MESSAGES.with(|m| {
            *m.borrow_mut() =
                Some(serde_json::from_str(CStr::from_ptr(text).to_str().unwrap()).unwrap())
        });
    }
    unsafe extern "C" fn conversation(
        _: *mut ffi::LiteRtLmEngine,
        _: *mut ffi::LiteRtLmConversationConfig,
    ) -> *mut ffi::LiteRtLmConversation {
        CREATES.with(|c| c.set(c.get() + 1));
        create()
    }
    let path = LiteRtLmProvider::bundled_library_path().unwrap();
    let mut native = unsafe { ffi::LiteRtLm::new(path) }.unwrap();
    native.litert_lm_session_config_create = create;
    native.litert_lm_session_config_delete = delete;
    native.litert_lm_session_config_set_max_output_tokens = set_int;
    native.litert_lm_conversation_config_create = create;
    native.litert_lm_conversation_config_delete = delete;
    native.litert_lm_conversation_config_set_session_config = set_pointer;
    native.litert_lm_conversation_config_set_thinking_config = set_pointer;
    native.litert_lm_conversation_config_set_extra_context = extra_context;
    native.litert_lm_conversation_config_set_enable_constrained_decoding = set_bool;
    native.litert_lm_conversation_config_set_system_message = set_string;
    native.litert_lm_conversation_config_set_messages = messages;
    native.litert_lm_thinking_config_create = create;
    native.litert_lm_thinking_config_delete = delete;
    native.litert_lm_thinking_config_set_enable_thinking = set_bool;
    native.litert_lm_conversation_create = conversation;
    native.litert_lm_conversation_delete = delete;
    unsafe extern "C" fn restored_count(_: *mut ffi::LiteRtLmConversation) -> i32 {
        200
    }
    native.litert_lm_conversation_get_token_count = restored_count;
    let api = Arc::new(Api(
        Arc::new(native),
        Some(set_prefill),
        true,
        None,
        false,
        None,
        None,
        None,
    ));
    for enabled in [false, true] {
        THINKING_CONTEXT.with(|values| values.borrow_mut().clear());
        let engine = unsafe { Resource::new(create(), delete, "test") }.unwrap();
        let mut options = checkpoint_options();
        options.thinking = enabled;
        let chat = unsafe { open_chat(&api, &engine, 2048, options, &[], &[]) }.unwrap();
        THINKING_CONTEXT.with(|values| {
            assert_eq!(
                *values.borrow(),
                vec![serde_json::json!({"enable_thinking":enabled})]
            )
        });
        drop(chat);
    }
    let history = vec![
        encode_input(&CoreMessage::text("question")),
        serde_json::json!({"role":"assistant","content":[{"type":"text","text":"answer"}]}),
    ];
    // Neither case queues a generation command or executes a historical tool.
    for (checkpoint, compaction, preparation, empty) in
        [(false, false), (true, false), (false, true), (true, true)]
            .into_iter()
            .flat_map(|(checkpoint, compaction)| {
                [OpenPreparation::Eager, OpenPreparation::OnRestoreOrSend]
                    .into_iter()
                    .map(move |preparation| (checkpoint, compaction, preparation))
            })
            .flat_map(|(checkpoint, compaction, preparation)| {
                [false, true]
                    .into_iter()
                    .map(move |empty| (checkpoint, compaction, preparation, empty))
            })
    {
        let history = if empty { vec![] } else { history.clone() };
        CREATES.with(|c| c.set(0));
        MESSAGES.with(|m| *m.borrow_mut() = None);
        PREFILLS.with(|values| values.borrow_mut().clear());
        let engine = unsafe { Resource::new(create(), delete, "test") }.unwrap();
        let (sender, receiver) = mpsc::channel();
        let (opened, open_result) = mpsc::channel();
        let options = checkpoint_options();
        sender
            .send(Command::Open(options.clone(), vec![], preparation, opened))
            .unwrap();
        let (configured, configuration) = mpsc::channel();
        sender
            .send(Command::Compaction(1, compaction, configured))
            .unwrap();
        let (done, result) = mpsc::channel();
        let checkpoint_result = if checkpoint {
            let (restored, result) = mpsc::channel();
            sender
                .send(Command::ToolCheckpoint(
                    1,
                    Some(tool_checkpoint(&history, &[], &options)),
                    None,
                    restored,
                ))
                .unwrap();
            Some(result)
        } else {
            sender
                .send(Command::ImportChat(1, history.clone(), done))
                .unwrap();
            None
        };
        sender.send(Command::Shutdown).unwrap();
        run_worker(&api, &engine, 2048, receiver);
        assert_eq!(open_result.recv().unwrap().unwrap(), 1);
        configuration.recv().unwrap().unwrap();
        let eager = matches!(preparation, OpenPreparation::Eager);
        let mut expected_prefills = if eager { vec![true] } else { vec![] };
        expected_prefills.push(true);
        PREFILLS.with(|values| assert_eq!(*values.borrow(), expected_prefills));
        if let Some(result) = checkpoint_result {
            result.recv().unwrap().unwrap();
        } else {
            result.recv().unwrap().unwrap();
        }
        CREATES.with(|c| assert_eq!(c.get(), if eager { 2 } else { 1 }));
        MESSAGES.with(|m| {
            let actual = m.borrow();
            if empty {
                assert!(actual.is_none());
                return;
            }
            let actual = actual.as_ref().unwrap().as_array().unwrap();
            assert_eq!(actual.len(), history.len());
            for (actual, expected) in actual.iter().zip(&history) {
                assert_eq!(actual["role"], expected["role"]);
                assert_eq!(actual["content"], expected["content"]);
                assert!(actual["tool_calls"].is_null());
            }
        });
    }
    // Retaining an interrupted turn must not create a native conversation.
    CREATES.with(|c| c.set(0));
    PREFILLS.with(|values| values.borrow_mut().clear());
    let engine = unsafe { Resource::new(create(), delete, "test") }.unwrap();
    let (sender, receiver) = mpsc::channel();
    let (opened, open_result) = mpsc::channel();
    let options = checkpoint_options();
    sender
        .send(Command::Open(
            options.clone(),
            vec![],
            OpenPreparation::OnRestoreOrSend,
            opened,
        ))
        .unwrap();
    let (retained, retention) = mpsc::channel();
    sender
        .send(Command::RetainInterrupted(
            1,
            tool_checkpoint(&history, &[], &options),
            retained,
        ))
        .unwrap();
    let (exported, export) = mpsc::channel();
    sender
        .send(Command::ToolCheckpoint(1, None, None, exported))
        .unwrap();
    sender.send(Command::Shutdown).unwrap();
    run_worker(&api, &engine, 2048, receiver);
    open_result.recv().unwrap().unwrap();
    retention.recv().unwrap().unwrap();
    let snapshot = export.recv().unwrap().unwrap();
    let retained_history = tool_checkpoint_history(&snapshot, &[], &options).unwrap();
    assert_eq!(retained_history.len(), history.len());
    for (retained, original) in retained_history.iter().zip(&history) {
        assert_eq!(retained["role"], original["role"]);
        assert_eq!(retained["content"], original["content"]);
        assert!(retained["tool_calls"].is_null());
    }
    CREATES.with(|c| assert_eq!(c.get(), 0));
    PREFILLS.with(|values| assert!(values.borrow().is_empty()));

    // A rejected replacement must not evict or re-prefill the active
    // native conversation. A no-op update on the original is a probe:
    // recovery would create another native conversation if it was evicted.
    CREATES.with(|c| c.set(0));
    PREFILLS.with(|values| values.borrow_mut().clear());
    let engine = unsafe { Resource::new(create(), delete, "test") }.unwrap();
    let (sender, receiver) = mpsc::channel();
    let (opened, original) = mpsc::channel();
    sender
        .send(Command::Open(
            checkpoint_options(),
            vec![],
            OpenPreparation::Eager,
            opened,
        ))
        .unwrap();
    let (opened, replacement) = mpsc::channel();
    sender
        .send(Command::Open(
            checkpoint_options(),
            vec![],
            OpenPreparation::OnRestoreOrSend,
            opened,
        ))
        .unwrap();
    let (restored, invalid) = mpsc::channel();
    sender
        .send(Command::ToolCheckpoint(
            2,
            Some("invalid".into()),
            None,
            restored,
        ))
        .unwrap();
    sender.send(Command::Close(2)).unwrap();
    let (changed, original_ready) = mpsc::channel();
    sender.send(Command::Thinking(1, false, changed)).unwrap();
    sender.send(Command::Shutdown).unwrap();
    run_worker(&api, &engine, 2048, receiver);
    assert_eq!(original.recv().unwrap().unwrap(), 1);
    assert_eq!(replacement.recv().unwrap().unwrap(), 2);
    assert!(invalid.recv().unwrap().is_err());
    original_ready.recv().unwrap().unwrap();
    CREATES.with(|c| assert_eq!(c.get(), 1));
    PREFILLS.with(|values| assert_eq!(*values.borrow(), vec![true]));
}
pub(super) fn completed_tool_history() -> Vec<serde_json::Value> {
    vec![
        serde_json::json!({"role":"user","content":[{"type":"text","text":"read clock"}]}),
        serde_json::json!({"role":"assistant","content":[],"tool_calls":[{"type":"function","function":{"name":tool().name,"arguments":{}}}]}),
        serde_json::json!({"role":"tool","content":[{"type":"tool_response","name":tool().name,"response":{"status":"ok","time":"12:00"}}]}),
        serde_json::json!({"role":"assistant","content":[]}),
    ]
}
#[test]
fn completed_tool_checkpoints_preserve_calls_results_and_empty_continuation() {
    let snapshot = tool_checkpoint(&completed_tool_history(), &[tool()], &checkpoint_options());
    let restored = tool_checkpoint_history(&snapshot, &[tool()], &checkpoint_options()).unwrap();
    assert_eq!(
        restored[1]["tool_calls"][0]["function"]["name"],
        tool().name
    );
    assert_eq!(restored[2]["content"][0]["response"]["time"], "12:00");
    assert_eq!(restored.len(), 4);
}
#[test]
fn checkpoints_preserve_reasoning_separately_and_validate_its_role_and_type() {
    let options = checkpoint_options();
    let mut chat = ChatState {
        live: None,
        options: options.clone(),
        history: vec![],
        stopped: false,
        history_bytes: 0,
        tools: vec![],
        tools_enabled: true,
        pending: vec![],
        compaction: false,
    };
    chat.record_content(
        encode_input(&CoreMessage::text("question")),
        &ResponseContent {
            text: "answer".into(),
            reasoning: "native reasoning".into(),
        },
    );
    let snapshot = tool_checkpoint(&chat.history, &[], &options);
    let restored = ordinary_checkpoint_history(&snapshot).unwrap();
    assert_eq!(restored[1]["reasoning_content"], "native reasoning");
    assert_eq!(restored[1]["content"][0]["text"], "answer");
    let mut value: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    value["messages"][1]["reasoning_content"] = serde_json::json!(17);
    assert!(ordinary_checkpoint_history(&value.to_string()).is_err());
    value["messages"][1]["reasoning_content"] = serde_json::json!("valid");
    value["messages"][0]["reasoning_content"] = serde_json::json!("wrong role");
    assert!(ordinary_checkpoint_history(&value.to_string()).is_err());

    let mut tools = completed_tool_history();
    tools[1]["reasoning_content"] = serde_json::json!("choose a declared tool");
    let snapshot = tool_checkpoint(&tools, &[tool()], &options);
    assert_eq!(
        tool_checkpoint_history(&snapshot, &[tool()], &options).unwrap()[1]["reasoning_content"],
        "choose a declared tool"
    );
}
#[test]
fn tool_availability_preserves_completed_context_and_removes_declarations() {
    let mut chat = ChatState {
        live: None,
        options: checkpoint_options(),
        history: completed_tool_history(),
        stopped: false,
        history_bytes: 0,
        tools: vec![tool()],
        tools_enabled: true,
        pending: vec![],
        compaction: false,
    };
    let before = chat.history.clone();
    validate_tool_switch(&chat, false).unwrap();
    chat.tools_enabled = false;
    assert!(chat.active_tools().is_empty());
    let snapshot = tool_checkpoint_enabled(&chat.history, &chat.tools, &chat.options, false);
    assert!(!checkpoint_tools_enabled(&snapshot).unwrap());
    let restored = tool_checkpoint_history(&snapshot, &chat.tools, &chat.options).unwrap();
    assert_eq!(restored[1]["tool_calls"], before[1]["tool_calls"]);
    assert_eq!(restored[2]["content"], before[2]["content"]);
    // Historical calls are context, but a new call while disabled is invalid.
    assert!(parse_tool_turn(&before[1], chat.active_tools(), 4).is_err());
    validate_tool_switch(&chat, true).unwrap();
    chat.tools_enabled = true;
    assert_eq!(chat.active_tools().len(), 1);
    assert_eq!(chat.history, before);
    chat.pending.push(ToolCall {
        id: "pending".into(),
        name: tool().name,
        arguments: serde_json::json!({}),
    });
    assert!(validate_tool_switch(&chat, false).is_err());
    assert!(chat.tools_enabled);
    chat.pending.clear();
    chat.stopped = true;
    assert!(validate_tool_switch(&chat, false).is_err());
    chat.stopped = false;
    chat.tools.clear();
    assert!(validate_tool_switch(&chat, true).is_err());
}
#[test]
fn explicit_empty_import_clears_context_without_regranting_tools() {
    let mut chat = ChatState {
        live: None,
        options: checkpoint_options(),
        history: completed_tool_history(),
        stopped: false,
        history_bytes: 1234,
        tools: vec![tool()],
        tools_enabled: false,
        pending: vec![],
        compaction: false,
    };
    chat.options.thinking = true;
    let old_history = chat.history.clone();
    assert!(
        import_chat_state(&mut chat, vec![encode_input(&CoreMessage::text("replace"))]).is_err()
    );
    assert_eq!(chat.history, old_history);
    import_chat_state(&mut chat, vec![]).unwrap();
    assert!(chat.history.is_empty());
    assert_eq!(chat.history_bytes, 0);
    assert!(!chat.tools_enabled);
    assert!(chat.active_tools().is_empty());
    assert_eq!(chat.tools.len(), 1);
    assert!(chat.options.thinking);
    chat.pending.push(ToolCall {
        id: "pending".into(),
        name: tool().name,
        arguments: serde_json::json!({}),
    });
    assert!(import_chat_state(&mut chat, vec![]).is_err());
    assert_eq!(chat.pending.len(), 1);
    chat.pending.clear();
    chat.stopped = true;
    assert!(import_chat_state(&mut chat, vec![]).is_err());
}
#[test]
fn portable_observations_import_as_text_without_pending_calls_or_new_grants() {
    let turns = crate::history::parse_document(r#"{"version":3,"turns":[{"input":[{"type":"text","text":"Run an action"}],"answer":null,"observations":[{"kind":"call","name":"unregistered-old-action","text":"{}"},{"kind":"result","name":"unregistered-old-action","text":"failed"}]}]}"#).unwrap();
    let messages = portable_native_history(&turns, &[InputModality::Text].into()).unwrap();
    assert!(messages.iter().all(|m| m.get("tool_calls").is_none()));
    let mut chat = ChatState {
        live: None,
        options: checkpoint_options(),
        history: vec![],
        stopped: false,
        history_bytes: 0,
        tools: vec![tool()],
        tools_enabled: false,
        pending: vec![],
        compaction: false,
    };
    import_chat_state(&mut chat, messages.clone()).unwrap();
    for (actual, expected) in chat.history.iter().zip(&messages) {
        assert_eq!(actual["role"], expected["role"]);
        assert_eq!(actual["content"], expected["content"]);
        assert!(actual["tool_calls"].is_null());
    }
    assert!(chat.pending.is_empty());
    assert!(!chat.tools_enabled);
    assert_eq!(chat.tools.len(), 1);
    let old = chat.history.clone();
    assert!(import_chat_state(&mut chat, messages).is_err());
    assert_eq!(chat.history, old);
}
#[test]
fn checkpoint_availability_is_strict_and_old_checkpoints_remain_readable() {
    let snapshot = tool_checkpoint(&completed_tool_history(), &[tool()], &checkpoint_options());
    let mut value: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    value.as_object_mut().unwrap().remove("toolsEnabled");
    assert!(checkpoint_tools_enabled(&value.to_string()).unwrap());
    assert!(tool_checkpoint_history(&value.to_string(), &[tool()], &checkpoint_options()).is_ok());
    for invalid in [
        serde_json::json!("false"),
        serde_json::json!(null),
        serde_json::json!(1),
    ] {
        value["toolsEnabled"] = invalid;
        assert!(
            tool_checkpoint_history(&value.to_string(), &[tool()], &checkpoint_options()).is_err()
        );
    }
}
#[test]
fn ordinary_import_preserves_owned_context_but_rejects_agent_calls() {
    let ordinary = vec![
        encode_input(&CoreMessage::text("Remember cobalt")),
        serde_json::json!({"role":"assistant","content":[{"type":"text","text":"Remembered"}]}),
    ];
    let snapshot = tool_checkpoint(&ordinary, &[], &checkpoint_options());
    let imported = ordinary_checkpoint_history(&snapshot).unwrap();
    assert_eq!(imported[0]["content"], ordinary[0]["content"]);
    assert!(ordinary_checkpoint_history(&tool_checkpoint(
        &completed_tool_history(),
        &[tool()],
        &checkpoint_options()
    ))
    .is_err());
    assert!(ordinary_checkpoint_history(&tool_checkpoint(
        &ordinary[..1],
        &[],
        &checkpoint_options()
    ))
    .is_err());
    // Catalog-stripping cannot make tool-bearing history ordinary.
    assert!(ordinary_checkpoint_history(&tool_checkpoint(
        &completed_tool_history(),
        &[],
        &checkpoint_options()
    ))
    .is_err());
}
#[test]
fn reconfiguration_validates_before_mutation_and_preserves_tool_history() {
    let mut chat = ChatState {
        live: None,
        options: checkpoint_options(),
        history: completed_tool_history(),
        stopped: false,
        history_bytes: 0,
        tools: vec![tool()],
        tools_enabled: true,
        pending: vec![],
        compaction: false,
    };
    let before = chat.history.clone();
    let changed = reconfiguration_options(
        &chat,
        2048,
        512,
        Some(SamplingOptions {
            temperature: 0.8,
            top_k: 40,
            top_p: 0.9,
            seed: 42,
        }),
    )
    .unwrap();
    assert_eq!(changed.max_output_tokens, 512);
    assert_eq!(changed.system_prompt, chat.options.system_prompt);
    assert_eq!(chat.history, before);
    assert!(reconfiguration_options(&chat, 2048, 0, None).is_err());
    assert!(reconfiguration_options(&chat, 2048, 2049, None).is_err());
    chat.stopped = true;
    assert!(reconfiguration_options(&chat, 2048, 512, None).is_err());
    chat.stopped = false;
    chat.pending.push(ToolCall {
        id: "pending".into(),
        name: tool().name,
        arguments: serde_json::json!({}),
    });
    assert!(reconfiguration_options(&chat, 2048, 512, None).is_err());
    assert_eq!(chat.history, before);
}
#[test]
#[ignore = "requires an existing host-provided model; no downloads"]
fn real_model_live_settings_preserve_completed_context() {
    let path = std::env::var("OMNIX_RECONFIGURATION_MODEL").expect("provide an existing model");
    let provider = LiteRtLmProvider::from_bundled(4096).unwrap();
    let provider = match std::env::var_os("OMNIX_RECONFIGURATION_CACHE") {
        Some(cache) => provider.with_cache_directory(Path::new(&cache)).unwrap(),
        None => provider,
    };
    let request = ModelRequest {
        format: ModelFormat::LiteRtLm,
        platform: current_platform().unwrap(),
        input_modalities: [InputModality::Text].into(),
        thinking: false,
        tools: false,
        preferred_provider: None,
    };
    let model = provider.load(&request, Path::new(&path)).unwrap();
    let mut chat = model
        .start_conversation(ConversationOptions {
            thinking: false,
            system_prompt: Some("Answer briefly. Remember facts given by the user.".into()),
            max_output_tokens: 64,
            sampling: None,
        })
        .unwrap();
    assert!(!chat
        .send("Remember my project code: cobalt-731. Acknowledge briefly.")
        .unwrap()
        .is_empty());
    let previous = chat.history().unwrap();
    chat.reconfigure(
        128,
        Some(SamplingOptions {
            temperature: 0.5,
            top_k: 40,
            top_p: 0.95,
            seed: 42,
        }),
    )
    .unwrap();
    assert_eq!(chat.history().unwrap(), previous);
    assert!(chat.reconfigure(0, None).is_err());
    let answer = chat.send("What is my project code?").unwrap();
    println!("After live settings update: {answer}");
    assert!(answer.contains("731"));
    assert_eq!(chat.history().unwrap().len(), previous.len() + 2);
}
#[test]
fn tool_checkpoints_preserve_sampling_and_reject_changed_sampler() {
    let mut options = checkpoint_options();
    options.sampling = Some(SamplingOptions {
        temperature: 0.7,
        top_k: 40,
        top_p: 0.95,
        seed: 42,
    });
    let snapshot = tool_checkpoint(&completed_tool_history(), &[tool()], &options);
    assert!(tool_checkpoint_history(&snapshot, &[tool()], &options).is_ok());
    options.sampling.as_mut().unwrap().seed = 43;
    assert!(tool_checkpoint_history(&snapshot, &[tool()], &options).is_err());
    options.sampling = None;
    assert!(tool_checkpoint_history(&snapshot, &[tool()], &options).is_err());
    let old = tool_checkpoint(&completed_tool_history(), &[tool()], &options);
    let mut value: serde_json::Value = serde_json::from_str(&old).unwrap();
    value.as_object_mut().unwrap().remove("sampling");
    assert!(tool_checkpoint_history(&value.to_string(), &[tool()], &options).is_ok());
}
#[test]
fn tool_checkpoints_preserve_valid_audio_and_reject_external_or_invalid_media() {
    let mut wav = b"RIFF".to_vec();
    wav.extend(38u32.to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(16000u32.to_le_bytes());
    wav.extend(32000u32.to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(2u32.to_le_bytes());
    wav.extend([0, 0]);
    let mut history = completed_tool_history();
    history[0] = encode_input(&CoreMessage {
        parts: vec![
            MessagePart::Text("Use the recording.".into()),
            MessagePart::Audio(wav),
        ],
    });
    let snapshot = tool_checkpoint(&history, &[tool()], &checkpoint_options());
    let restored = tool_checkpoint_history(&snapshot, &[tool()], &checkpoint_options()).unwrap();
    assert_eq!(restored[0]["content"], history[0]["content"]);
    assert_eq!(restored[2]["content"], history[2]["content"]);
    // Ordinary conversations use the same owned media context, without a tool catalog.
    let ordinary = vec![
        history[0].clone(),
        serde_json::json!({
            "role":"assistant", "content":[{"type":"text", "text":"Heard your recording."}]
        }),
    ];
    let snapshot = tool_checkpoint(&ordinary, &[], &checkpoint_options());
    let restored = tool_checkpoint_history(&snapshot, &[], &checkpoint_options()).unwrap();
    for (restored, original) in restored.iter().zip(&ordinary) {
        assert_eq!(restored["role"], original["role"]);
        assert_eq!(restored["content"], original["content"]);
    }
    assert!(tool_checkpoint_history(&snapshot, &[tool()], &checkpoint_options()).is_err());
    for invalid in [
        serde_json::json!({"type":"audio","blob":"AAAA"}),
        serde_json::json!({"type":"audio","path":"/private/recording.wav"}),
        serde_json::json!({"type":"audio","blob":"%%%"}),
        serde_json::json!({"type":"image","blob":"AAAA"}),
    ] {
        history[0]["content"] = serde_json::json!([invalid]);
        assert!(tool_checkpoint_history(
            &tool_checkpoint(&history, &[tool()], &checkpoint_options()),
            &[tool()],
            &checkpoint_options()
        )
        .is_err());
    }
    assert!(tool_checkpoint_history(
        &" ".repeat(16 * 1024 * 1024 + 1),
        &[tool()],
        &checkpoint_options()
    )
    .is_err());
}
#[test]
fn tool_checkpoints_reject_incomplete_changed_and_media_context() {
    let history = completed_tool_history();
    for length in 1..history.len() {
        let snapshot = tool_checkpoint(&history[..length], &[tool()], &checkpoint_options());
        assert!(tool_checkpoint_history(&snapshot, &[tool()], &checkpoint_options()).is_err());
    }
    let snapshot = tool_checkpoint(&history, &[tool()], &checkpoint_options());
    let mut changed = tool();
    changed.parameters =
        serde_json::json!({"type":"object","properties":{"changed":{"type":"string"}}});
    assert!(tool_checkpoint_history(&snapshot, &[changed], &checkpoint_options()).is_err());
    let mut options = checkpoint_options();
    options.system_prompt = None;
    assert!(tool_checkpoint_history(&snapshot, &[tool()], &options).is_err());
    let mut history = history;
    history[0]["content"] = serde_json::json!([{"type":"audio","data":"AAAA"}]);
    let snapshot = tool_checkpoint(&history, &[tool()], &checkpoint_options());
    assert!(tool_checkpoint_history(&snapshot, &[tool()], &checkpoint_options()).is_err());
}
#[test]
fn tool_checkpoints_reject_wrong_result_name_role_version_and_oversized_data() {
    let snapshot = tool_checkpoint(&completed_tool_history(), &[tool()], &checkpoint_options());
    for (field, value) in [
        ("version", serde_json::json!(2)),
        ("runtime", serde_json::json!("other")),
    ] {
        let mut invalid: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
        invalid[field] = value;
        assert!(
            tool_checkpoint_history(&invalid.to_string(), &[tool()], &checkpoint_options())
                .is_err()
        );
    }
    for role in ["system", "user"] {
        let mut history = completed_tool_history();
        history[2]["role"] = serde_json::json!(role);
        assert!(tool_checkpoint_history(
            &tool_checkpoint(&history, &[tool()], &checkpoint_options()),
            &[tool()],
            &checkpoint_options()
        )
        .is_err());
    }
    let mut history = completed_tool_history();
    history[2]["content"][0]["name"] = serde_json::json!("other");
    assert!(tool_checkpoint_history(
        &tool_checkpoint(&history, &[tool()], &checkpoint_options()),
        &[tool()],
        &checkpoint_options()
    )
    .is_err());
    assert!(
        tool_checkpoint_history(&" ".repeat(1_048_577), &[tool()], &checkpoint_options()).is_err()
    );
}
