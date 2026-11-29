//! Optional cancelled-turn recovery supplied by the pinned native runtime patch.
use super::*;

pub(super) type RewindCancelledTurn = unsafe extern "C" fn(
    *mut ffi::LiteRtLmConversation,
    *const std::ffi::c_char,
    *const std::ffi::c_char,
    *const ffi::LiteRtLmConversationOptionalArgs,
    *mut i32,
) -> i32;

fn rewound(code: i32, last_end: i32) -> bool {
    // The pinned extension reports 2 for a cancelled send. A completed send
    // changes nothing and cannot establish that the visible partial was kept.
    code == 0 && last_end == 2
}

pub(super) unsafe fn recover(
    chat: &mut ChatState,
    api: &Arc<Api>,
    checkpoint: &str,
    message: &CoreMessage,
    partial: &str,
) -> Result<bool, CoreError> {
    let Some(rewind) = api.7 else {
        return Ok(false);
    };
    if !chat.stopped || chat.live.is_none() || !chat.pending.is_empty() {
        return Ok(false);
    }
    let history = tool_checkpoint_history(checkpoint, &chat.tools, &chat.options)?;
    let current = tool_checkpoint_history(
        &tool_checkpoint_enabled(
            &chat.history,
            &chat.tools,
            &chat.options,
            chat.tools_enabled,
        ),
        &chat.tools,
        &chat.options,
    )?;
    if history != current || checkpoint_tools_enabled(checkpoint)? != chat.tools_enabled {
        return Ok(false);
    }
    let input = encode_input(message);
    let output =
        serde_json::json!({"role":"assistant", "content":[{"type":"text", "text":partial}]});
    if chat.history.len() + 2 > 200
        || chat
            .history_bytes
            .saturating_add(input.to_string().len())
            .saturating_add(output.to_string().len())
            > 64 * 1024 * 1024
    {
        return Ok(false);
    }
    let exchange = CString::new(serde_json::json!([input, output]).to_string())
        .map_err(|_| CoreError::InvalidRequest)?;
    let extra = request_template_context(api, chat.options.thinking, true);
    let started = std::time::Instant::now();
    let mut last_end = 0;
    let code = rewind(
        chat.live.as_ref().unwrap().0,
        exchange.as_ptr(),
        extra.as_ptr(),
        ptr::null(),
        &mut last_end,
    );
    let retained = rewound(code, last_end);
    log::info!(
        "[Omnix][rewind] retained={retained} code={code} lastEnd={last_end} elapsedMs={}",
        started.elapsed().as_millis()
    );
    if !retained {
        chat.live.take();
        return Ok(false);
    }
    chat.history_bytes += input.to_string().len() + output.to_string().len();
    chat.history.extend([input, output]);
    chat.stopped = false;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    thread_local! {
        static OUTCOME: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((0, 2)) };
        static CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }
    unsafe extern "C" fn delete(pointer: *mut ffi::LiteRtLmConversation) {
        drop(Box::from_raw(pointer.cast::<u8>()));
    }
    unsafe extern "C" fn native_rewind(
        _: *mut ffi::LiteRtLmConversation,
        exchange: *const std::ffi::c_char,
        extra: *const std::ffi::c_char,
        _: *const ffi::LiteRtLmConversationOptionalArgs,
        end: *mut i32,
    ) -> i32 {
        CALLS.with(|calls| calls.set(calls.get() + 1));
        let data: serde_json::Value =
            serde_json::from_str(CStr::from_ptr(exchange).to_str().unwrap()).unwrap();
        assert_eq!(data[0], encode_input(&CoreMessage::text("follow through")));
        assert_eq!(data[1]["content"][0]["text"], "partial answer");
        assert!(!extra.is_null());
        OUTCOME.with(|result| {
            let (code, last) = result.get();
            *end = last;
            code
        })
    }
    fn state() -> ChatState {
        ChatState {
            live: Some(Resource(Box::into_raw(Box::new(0u8)).cast(), delete)),
            options: ConversationOptions {
                thinking: false,
                system_prompt: None,
                max_output_tokens: 1024,
                sampling: None,
            },
            history: vec![
                encode_input(&CoreMessage::text("earlier")),
                serde_json::json!({"role":"assistant","content":[{"type":"text","text":"answer"}]}),
            ],
            history_bytes: 0,
            stopped: true,
            tools: vec![],
            tools_enabled: false,
            pending: vec![],
            compaction: true,
        }
    }
    #[test]
    fn successful_native_rewind_preserves_the_handle_and_commits_only_the_partial_exchange() {
        let mut api = super::super::completion::native_tests::test_api();
        Arc::get_mut(&mut api).unwrap().7 = Some(native_rewind);
        for (code, end) in [(0, 2), (0, 1), (5, 2)] {
            OUTCOME.with(|value| value.set((code, end)));
            let mut chat = state();
            let original = chat.history.clone();
            let pointer = chat.live.as_ref().unwrap().0;
            let checkpoint =
                tool_checkpoint_enabled(&chat.history, &chat.tools, &chat.options, false);
            let retained = unsafe {
                recover(
                    &mut chat,
                    &api,
                    &checkpoint,
                    &CoreMessage::text("follow through"),
                    "partial answer",
                )
            }
            .unwrap();
            assert_eq!(retained, code == 0 && end == 2);
            if retained {
                assert_eq!(chat.live.as_ref().unwrap().0, pointer);
                assert_eq!(chat.history.len(), original.len() + 2);
                assert_eq!(&chat.history[..original.len()], original);
                assert!(!chat.stopped);
            } else {
                assert!(chat.live.is_none());
                assert_eq!(chat.history, original);
                assert!(chat.stopped);
            }
        }
    }
    #[test]
    fn unsupported_or_mismatched_context_does_not_invoke_native_rewind() {
        let mut api = super::super::completion::native_tests::test_api();
        CALLS.with(|calls| calls.set(0));
        let mut chat = state();
        let checkpoint = tool_checkpoint_enabled(&chat.history, &chat.tools, &chat.options, false);
        assert!(!unsafe {
            recover(
                &mut chat,
                &api,
                &checkpoint,
                &CoreMessage::text("follow through"),
                "partial answer",
            )
        }
        .unwrap());
        Arc::get_mut(&mut api).unwrap().7 = Some(native_rewind);
        chat.history[0] = encode_input(&CoreMessage::text("changed"));
        assert!(!unsafe {
            recover(
                &mut chat,
                &api,
                &checkpoint,
                &CoreMessage::text("follow through"),
                "partial answer",
            )
        }
        .unwrap());
        assert_eq!(CALLS.with(|calls| calls.get()), 0);
        assert!(chat.live.is_some());
    }
    #[test]
    fn only_a_successfully_rewound_cancelled_turn_can_reuse_the_cache() {
        assert!(rewound(0, 2));
        for end in [0, 1, 3, 4, -1] {
            assert!(!rewound(0, end));
        }
        for code in [-1, 1, 5, 12] {
            assert!(!rewound(code, 2));
        }
    }
}
