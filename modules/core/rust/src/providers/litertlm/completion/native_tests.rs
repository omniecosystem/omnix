//! Mock-C-ABI qualification: actual adapter lifecycle, streaming and checkpoint path.
use super::*;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

thread_local! {
    static QUEUE: RefCell<VecDeque<(String, i32)>> = const { RefCell::new(VecDeque::new()) };
    static CONFIG: RefCell<Vec<serde_json::Value>> = const { RefCell::new(Vec::new()) };
    static HISTORIES: RefCell<Vec<Vec<serde_json::Value>>> = const { RefCell::new(Vec::new()) };
    static TOOLS: Cell<usize> = const { Cell::new(0) };
    static LIVE: Cell<usize> = const { Cell::new(0) };
    static MAX_LIVE: Cell<usize> = const { Cell::new(0) };
    static INPUTS: RefCell<Vec<serde_json::Value>> = const { RefCell::new(Vec::new()) };
    static EXTRA_CONTEXTS: RefCell<Vec<serde_json::Value>> = const { RefCell::new(Vec::new()) };
}

#[test]
fn every_stream_and_sync_send_supplies_its_explicit_thinking_value() {
    let api = test_api();
    let chat = Resource(unsafe { create() }, delete);
    let input = encode_input(&CoreMessage::text("Hello"));
    for thinking in [false, true] {
        QUEUE.with(|q| *q.borrow_mut() = VecDeque::from([("Hello".into(), 64)]));
        unsafe {
            generate(
                &api,
                &chat,
                4096,
                &input,
                Box::new(|_| true),
                &Arc::new(AtomicBool::new(false)),
                thinking,
            )
            .unwrap();
            send(&api, &chat, 4096, &input, thinking).unwrap();
        }
    }
    EXTRA_CONTEXTS.with(|v| {
        assert_eq!(
            *v.borrow(),
            vec![
                serde_json::json!({"enable_thinking":false}),
                serde_json::json!({"enable_thinking":false}),
                serde_json::json!({"enable_thinking":true}),
                serde_json::json!({"enable_thinking":true}),
            ]
        )
    });
}

unsafe fn record_context(context: *const std::ffi::c_char) {
    assert!(!context.is_null());
    EXTRA_CONTEXTS.with(|v| {
        v.borrow_mut()
            .push(serde_json::from_str(CStr::from_ptr(context).to_str().unwrap()).unwrap())
    });
}
unsafe extern "C" fn sync_send(
    _: *mut ffi::LiteRtLmConversation,
    _: *const std::ffi::c_char,
    context: *const std::ffi::c_char,
    _: *const ffi::LiteRtLmConversationOptionalArgs,
) -> *mut ffi::LiteRtLmJsonResponse {
    record_context(context);
    CString::new("{\"role\":\"assistant\",\"content\":[{\"type\":\"text\",\"text\":\"Hello\"}]}")
        .unwrap()
        .into_raw()
        .cast()
}
unsafe extern "C" fn response_string(
    response: *const ffi::LiteRtLmJsonResponse,
) -> *const std::ffi::c_char {
    response.cast()
}
unsafe extern "C" fn delete_response(response: *mut ffi::LiteRtLmJsonResponse) {
    drop(CString::from_raw(response.cast()));
}

#[test]
fn compacted_tool_result_that_still_overflows_gets_one_stronger_model_only_retry() {
    let api = test_api();
    let engine = Resource(unsafe { create() }, delete);
    let diagnostic = "INVALID_ARGUMENT: Input token ids are too long. Exceeding the maximum number of tokens allowed: 4383 >= 4096";
    for (final_failure, reasoning_only) in [(false, false), (true, false), (false, true)] {
        LIVE.with(|v| v.set(1));
        MAX_LIVE.with(|v| v.set(1));
        INPUTS.with(|v| v.borrow_mut().clear());
        QUEUE.with(|queue| {
            *queue.borrow_mut() = VecDeque::from([
                (
                    if reasoning_only {
                        "@reason:Unfinished planning".into()
                    } else {
                        format!("@error:{diagnostic}")
                    },
                    4096,
                ),
                ("Older summary".into(), 32),
                (format!("@error:{diagnostic}"), 4096),
                (
                    "Completed steps: guidance loaded; no external effect repeated.".into(),
                    32,
                ),
                (
                    if final_failure {
                        format!("@error:{diagnostic}")
                    } else {
                        "Result acknowledged".into()
                    },
                    128,
                ),
            ]);
        });
        let request = encode_input(&CoreMessage::text("Read my selected notifications"));
        let pending = serde_json::json!({"role":"assistant","content":[],"tool_calls":[
            {"id":"pending","type":"function","function":{"name":"read","arguments":{}}}
        ]});
        let history = vec![
            encode_input(&CoreMessage::text("Older question")),
            serde_json::json!({"role":"assistant","content":[{"type":"text","text":"Older answer"}]}),
            request.clone(),
            serde_json::json!({"role":"assistant","content":[],"tool_calls":[{"id":"done","type":"function","function":{"name":"load_skill","arguments":{"name":"read"}}}]}),
            serde_json::json!({"role":"tool","content":[{"type":"tool_response","name":"load_skill","response":{"instructions":"Long guidance"}}]}),
            pending.clone(),
        ];
        let input = serde_json::json!({"role":"tool","content":[{"type":"tool_response","name":"read","response":{"status":"succeeded","observations":"Preserve this result exactly"}}]});
        let call = ToolCall {
            id: "pending".into(),
            name: "read".into(),
            arguments: serde_json::json!({}),
        };
        let mut chat = ChatState {
            live: Some(Resource(unsafe { create() }, close)),
            options: ConversationOptions {
                max_output_tokens: 1024,
                thinking: false,
                system_prompt: None,
                sampling: None,
            },
            history: history.clone(),
            history_bytes: 0,
            stopped: false,
            tools: vec![],
            tools_enabled: false,
            pending: vec![call.clone()],
            compaction: true,
        };
        let delivery = compaction::Delivery::new(Box::new(|_| true));
        let cancel = Arc::new(AtomicBool::new(false));
        let result = unsafe {
            chat.with_completion(
                &api,
                &engine,
                4096,
                &cancel,
                &delivery.answer_emitted,
                &input,
                delivery.consumer(),
                |live| {
                    generate(
                        &api,
                        live,
                        4096,
                        &input,
                        delivery.consumer(),
                        &cancel,
                        false,
                    )
                },
            )
        };
        if final_failure {
            assert!(compaction::input_limit(&result.unwrap_err()));
            assert_eq!(chat.history, history);
        } else {
            assert!(result.is_ok());
            assert_eq!(&chat.history[2..], &[request, pending]);
        }
        assert_eq!(chat.pending, vec![call]);
        INPUTS.with(|v| {
            let inputs = v.borrow();
            assert_eq!(inputs.len(), 5);
            for index in [0, 2, 4] {
                assert_eq!(inputs[index], input);
            }
        });
        assert!(QUEUE.with(|v| v.borrow().is_empty()));
        drop(chat);
        LIVE.with(|v| assert_eq!(v.get(), 0));
        MAX_LIVE.with(|v| assert_eq!(v.get(), 1));
    }
}

unsafe extern "C" fn create<T>() -> *mut T {
    Box::into_raw(Box::new(0i32)).cast()
}
unsafe extern "C" fn delete<T>(pointer: *mut T) {
    drop(Box::from_raw(pointer.cast::<i32>()));
}
unsafe extern "C" fn config() -> *mut ffi::LiteRtLmConversationConfig {
    CONFIG.with(|value| value.borrow_mut().clear());
    create()
}
unsafe extern "C" fn set_int<T>(_: *mut T, _: i32) {}
unsafe extern "C" fn set_bool<T>(_: *mut T, _: bool) {}
unsafe extern "C" fn set_pointer<T, U>(_: *mut T, _: *const U) {}
unsafe extern "C" fn set_text<T>(_: *mut T, _: *const std::ffi::c_char) {}
unsafe extern "C" fn messages(
    _: *mut ffi::LiteRtLmConversationConfig,
    text: *const std::ffi::c_char,
) {
    CONFIG.with(|value| {
        *value.borrow_mut() = serde_json::from_str(CStr::from_ptr(text).to_str().unwrap()).unwrap()
    });
}
unsafe extern "C" fn tools(_: *mut ffi::LiteRtLmConversationConfig, _: *const std::ffi::c_char) {
    TOOLS.with(|value| value.set(value.get() + 1));
}
unsafe extern "C" fn conversation(
    _: *mut ffi::LiteRtLmEngine,
    _: *mut ffi::LiteRtLmConversationConfig,
) -> *mut ffi::LiteRtLmConversation {
    CONFIG.with(|config| {
        HISTORIES.with(|histories| histories.borrow_mut().push(config.borrow().clone()))
    });
    LIVE.with(|live| {
        live.set(live.get() + 1);
        MAX_LIVE.with(|max| max.set(max.get().max(live.get())));
    });
    create()
}
unsafe extern "C" fn close(pointer: *mut ffi::LiteRtLmConversation) {
    LIVE.with(|live| live.set(live.get() - 1));
    delete(pointer);
}
unsafe extern "C" fn count(pointer: *mut ffi::LiteRtLmConversation) -> i32 {
    *pointer.cast::<i32>()
}
unsafe extern "C" fn chunk_text(chunk: *const ffi::LiteRtLmStreamChunk) -> *const std::ffi::c_char {
    chunk.cast()
}
unsafe extern "C" fn chunk_error(
    chunk: *const ffi::LiteRtLmStreamChunk,
) -> *const std::ffi::c_char {
    let text = chunk.cast::<std::ffi::c_char>();
    if CStr::from_ptr(text).to_bytes().starts_with(b"@error:") {
        text.add(7)
    } else {
        ptr::null()
    }
}
unsafe extern "C" fn final_chunk(_: *const ffi::LiteRtLmStreamChunk) -> bool {
    true
}
unsafe extern "C" fn stream(
    chat: *mut ffi::LiteRtLmConversation,
    input: *const std::ffi::c_char,
    context: *const std::ffi::c_char,
    _: *const ffi::LiteRtLmConversationOptionalArgs,
    callback: ffi::LiteRtLmStreamCallback,
    data: *mut std::ffi::c_void,
) -> i32 {
    record_context(context);
    let (text, tokens) = QUEUE.with(|queue| queue.borrow_mut().pop_front().unwrap());
    INPUTS.with(|inputs| {
        inputs
            .borrow_mut()
            .push(serde_json::from_str(CStr::from_ptr(input).to_str().unwrap()).unwrap())
    });
    *chat.cast::<i32>() = tokens;
    let json = CString::new(if text.starts_with("@error:") {
        text
    } else if let Some(reasoning) = text.strip_prefix("@reason:") {
        serde_json::json!({"role":"assistant","content":[],"reasoning_content":reasoning})
            .to_string()
    } else {
        serde_json::json!({"role":"assistant","content":[{"type":"text","text":text}]}).to_string()
    })
    .unwrap();
    callback.unwrap()(data, json.as_ptr().cast());
    0
}

pub(crate) fn test_api() -> Arc<Api> {
    EXTRA_CONTEXTS.with(|v| v.borrow_mut().clear());
    let path = LiteRtLmProvider::bundled_library_path().unwrap();
    let mut native = unsafe { ffi::LiteRtLm::new(path) }.unwrap();
    native.litert_lm_session_config_create = create;
    native.litert_lm_session_config_delete = delete;
    native.litert_lm_session_config_set_max_output_tokens = set_int;
    native.litert_lm_conversation_config_create = config;
    native.litert_lm_conversation_config_delete = delete;
    native.litert_lm_conversation_config_set_session_config = set_pointer;
    native.litert_lm_conversation_config_set_thinking_config = set_pointer;
    native.litert_lm_conversation_config_set_extra_context = set_text;
    native.litert_lm_conversation_config_set_enable_constrained_decoding = set_bool;
    native.litert_lm_conversation_config_set_system_message = set_text;
    native.litert_lm_conversation_config_set_messages = messages;
    native.litert_lm_conversation_config_set_tools = tools;
    native.litert_lm_thinking_config_create = create;
    native.litert_lm_thinking_config_delete = delete;
    native.litert_lm_thinking_config_set_enable_thinking = set_bool;
    native.litert_lm_conversation_create = conversation;
    native.litert_lm_conversation_delete = close;
    native.litert_lm_conversation_get_token_count = count;
    native.litert_lm_conversation_send_message_stream = stream;
    native.litert_lm_conversation_send_message = sync_send;
    native.litert_lm_json_response_get_string = response_string;
    native.litert_lm_json_response_delete = delete_response;
    native.litert_lm_stream_chunk_get_text = chunk_text;
    native.litert_lm_stream_chunk_get_error = chunk_error;
    native.litert_lm_stream_chunk_is_final = final_chunk;
    Arc::new(Api(
        Arc::new(native),
        None,
        false,
        None,
        false,
        None,
        None,
        None,
    ))
}

#[test]
fn native_prefill_block_limit_recovers_only_when_enabled_without_replaying_a_tool() {
    let api = test_api();
    let engine = Resource(unsafe { create() }, delete);
    let diagnostic = "FAILED_PRECONDITION: Chosen prefill work group size exceeds available state entries (126).";
    for enabled in [false, true] {
        for pending in [false, true] {
            TOOLS.with(|v| v.set(0));
            HISTORIES.with(|v| v.borrow_mut().clear());
            INPUTS.with(|v| v.borrow_mut().clear());
            LIVE.with(|v| v.set(1));
            MAX_LIVE.with(|v| v.set(1));
            QUEUE.with(|queue| {
                let mut queue = queue.borrow_mut();
                queue.clear();
                queue.push_back((format!("@error:{diagnostic}"), 3970));
                if enabled {
                    queue.push_back(("Earlier conversation summary".into(), 32));
                    queue.push_back(("Observed result acknowledged.".into(), 200));
                }
            });
            let call = ToolCall {
                id: "observed-once".into(),
                name: "effect".into(),
                arguments: serde_json::json!({}),
            };
            let current = vec![
                encode_input(&CoreMessage::text("Current request")),
                serde_json::json!({"role":"assistant","content":[],"tool_calls":[
                    {"id":call.id,"type":"function","function":{"name":"effect","arguments":{}}}
                ]}),
            ];
            let mut history = vec![
                encode_input(&CoreMessage::text("Previous question")),
                serde_json::json!({"role":"assistant","content":[{"type":"text","text":"Previous answer"}]}),
            ];
            if pending {
                history.extend(current.clone());
            }
            let original = history.clone();
            // The host already executed this effect before providing its result.
            // Recovery receives recorded data; it has no host-dispatch callback.
            let input = if pending {
                serde_json::json!({"role":"tool","content":[
                    {"type":"tool_response","name":"effect","response":{"status":"observed"}}
                ]})
            } else {
                encode_input(&CoreMessage::text("Next question"))
            };
            let mut chat = ChatState {
                compaction: enabled,
                live: Some(Resource(unsafe { create() }, close)),
                options: ConversationOptions {
                    max_output_tokens: 1024,
                    thinking: false,
                    system_prompt: None,
                    sampling: None,
                },
                history,
                history_bytes: 0,
                stopped: false,
                tools: vec![],
                tools_enabled: false,
                pending: if pending { vec![call.clone()] } else { vec![] },
            };
            let phases = Arc::new(std::sync::Mutex::new(Vec::new()));
            let observed = phases.clone();
            let delivery = compaction::Delivery::new(Box::new(move |event| {
                if let ConversationDelta::Progress(phase) = event {
                    observed.lock().unwrap().push(phase);
                }
                true
            }));
            let cancel = Arc::new(AtomicBool::new(false));
            let result = unsafe {
                chat.with_compaction(
                    &api,
                    &engine,
                    4096,
                    &cancel,
                    &delivery.emitted,
                    &delivery,
                    |live| {
                        generate(
                            &api,
                            live,
                            4096,
                            &input,
                            delivery.consumer(),
                            &cancel,
                            false,
                        )
                    },
                )
            };
            assert!(!cancel.load(Ordering::Acquire));
            if enabled {
                assert_eq!(
                    response_content(&result.unwrap(), false).unwrap().text,
                    "Observed result acknowledged."
                );
                assert_eq!(
                    *phases.lock().unwrap(),
                    vec![
                        RecoveryPhase::SummarizingContext,
                        RecoveryPhase::RestoringContext,
                        RecoveryPhase::ResumingResponse
                    ]
                );
                assert_eq!(
                    chat.history[1]["content"][0]["text"],
                    "Earlier conversation summary"
                );
                assert_eq!(
                    &chat.history[2..],
                    if pending { current.as_slice() } else { &[] }
                );
                INPUTS.with(|values| {
                    let inputs = values.borrow();
                    assert_eq!(inputs.len(), 3);
                    assert_eq!(inputs[0], input);
                    assert_eq!(inputs[2], input); // Retry inference input, not the device action.
                });
            } else {
                assert_eq!(
                    result.unwrap_err(),
                    failure(&format!("stream-generation-failed: {diagnostic}"))
                );
                assert_eq!(chat.history, original);
                assert!(phases.lock().unwrap().is_empty());
                INPUTS.with(|values| assert_eq!(*values.borrow(), vec![input.clone()]));
            }
            assert_eq!(chat.pending, if pending { vec![call] } else { vec![] });
            drop(chat);
            TOOLS.with(|v| assert_eq!(v.get(), 0));
            LIVE.with(|v| assert_eq!(v.get(), 0));
            MAX_LIVE.with(|v| assert_eq!(v.get(), 1));
            QUEUE.with(|queue| assert!(queue.borrow().is_empty()));
        }
    }
}

#[test]
fn native_continuation_compacts_preserves_partial_and_never_redeclares_or_replays_tools() {
    let api = test_api();
    let engine = Resource(unsafe { create() }, delete);
    let input = encode_input(&CoreMessage::text("Tell me a story"));
    let old = vec![
        encode_input(&CoreMessage::text("Old question")),
        serde_json::json!({"role":"assistant","content":[{"type":"text","text":"Old answer"}]}),
    ];
    for has_older_history in [true, false] {
        TOOLS.with(|v| v.set(0));
        HISTORIES.with(|v| v.borrow_mut().clear());
        LIVE.with(|v| v.set(1));
        MAX_LIVE.with(|v| v.set(1));
        QUEUE.with(|queue| {
            let mut queue = queue.borrow_mut();
            queue.clear();
            if has_older_history {
                queue.push_back(("Older context summary".into(), 128));
            }
            queue.push_back((" warm blanket.".into(), 200));
        });
        let mut chat = ChatState {
            compaction: true,
            live: Some(Resource(unsafe { create() }, close)),
            options: ConversationOptions {
                max_output_tokens: 1024,
                thinking: false,
                system_prompt: None,
                sampling: None,
            },
            history: if has_older_history {
                old.clone()
            } else {
                vec![]
            },
            history_bytes: 0,
            stopped: false,
            tools: vec![ToolDefinition {
                name: "effect".into(),
                description: "Device action".into(),
                parameters: serde_json::json!({"type":"object","properties":{},"required":[],"additionalProperties":false}),
            }],
            tools_enabled: true,
            pending: vec![],
        };
        let delivered = Arc::new(std::sync::Mutex::new(String::new()));
        let received = delivered.clone();
        let phases = Arc::new(std::sync::Mutex::new(Vec::new()));
        let progress = phases.clone();
        let raw = unsafe { chat.with_completion(&api, &engine, 4096, &Arc::new(AtomicBool::new(false)), &AtomicBool::new(true), &input,
            Box::new(move |event| { match event {
                ConversationDelta::Text(value) => received.lock().unwrap().push_str(&value),
                ConversationDelta::Progress(phase) => progress.lock().unwrap().push(phase),
                _ => {},
            } true }),
            |_| Ok(serde_json::json!({"role":"assistant","content":[{"type":"text","text":"a soft,"}], FULL:true}))) }.unwrap();
        assert_eq!(
            response_content(&raw, false).unwrap().text,
            "a soft, warm blanket."
        );
        assert_eq!(*delivered.lock().unwrap(), " warm blanket.");
        assert!(chat.live.is_none());
        assert_eq!(
            *phases.lock().unwrap(),
            if has_older_history {
                vec![
                    RecoveryPhase::SummarizingContext,
                    RecoveryPhase::RestoringContext,
                    RecoveryPhase::ResumingResponse,
                ]
            } else {
                vec![
                    RecoveryPhase::RestoringContext,
                    RecoveryPhase::ResumingResponse,
                ]
            }
        );
        assert_eq!(chat.history.len(), if has_older_history { 2 } else { 0 });
        chat.history.extend([input.clone(), raw]);
        let checkpoint = tool_checkpoint_enabled(&chat.history, &chat.tools, &chat.options, true);
        assert!(tool_checkpoint_history(&checkpoint, &chat.tools, &chat.options).is_ok());
        TOOLS.with(|v| assert_eq!(v.get(), 0));
        LIVE.with(|v| assert_eq!(v.get(), 0));
        MAX_LIVE.with(|v| assert_eq!(v.get(), 1));
        QUEUE.with(|v| assert!(v.borrow().is_empty()));
        HISTORIES.with(|v| {
            let histories = v.borrow();
            let history = histories.last().unwrap();
            assert_eq!(history[history.len() - 2], input);
            assert_eq!(
                response_content(history.last().unwrap(), false)
                    .unwrap()
                    .text,
                "a soft,"
            );
        });
    }
}
