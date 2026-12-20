// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Translate callbacks and collect incremental output.

use super::*;

struct CallbackState {
    api: Arc<Api>,
    chunks: mpsc::SyncSender<Result<String, CoreError>>,
    terminal: mpsc::Sender<Result<(), CoreError>>,
    overflow: Arc<AtomicBool>,
    raw: bool,
}

pub(super) fn stream_generation_failure(message: &CStr) -> CoreError {
    let detail: String = message.to_string_lossy().chars().take(2048).collect();
    if detail.trim().is_empty() {
        failure("stream-generation-failed")
    } else {
        failure(&format!("stream-generation-failed: {detail}"))
    }
}

// The pinned upstream callback ABI borrows both chunk and text only for this
// call. Own the callback state locally and copy text before handing it off.
unsafe extern "C" fn stream_callback(
    data: *mut std::ffi::c_void,
    chunk: *const ffi::LiteRtLmStreamChunk,
) {
    let pointer = data.cast::<CallbackState>();
    Arc::increment_strong_count(pointer);
    let state = Arc::from_raw(pointer);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if chunk.is_null() {
            let _ = state.chunks.try_send(Err(failure("stream-chunk-missing")));
            state.overflow.store(true, Ordering::Release);
            return;
        }
        let native_error = (state.api.0.litert_lm_stream_chunk_get_error)(chunk);
        if !native_error.is_null() {
            // The error is borrowed only during this callback, just like text.
            // Copy its diagnostic before forwarding the terminal/chunk result.
            let error = stream_generation_failure(CStr::from_ptr(native_error));
            if (state.api.0.litert_lm_stream_chunk_is_final)(chunk) {
                let _ = state.terminal.send(Err(error));
            } else {
                let _ = state.chunks.try_send(Err(error));
                state.overflow.store(true, Ordering::Release);
            }
            return;
        }
        let text = (state.api.0.litert_lm_stream_chunk_get_text)(chunk);
        if !text.is_null() {
            let owned = CStr::from_ptr(text)
                .to_str()
                .map_err(|_| failure("response-encoding"))
                .and_then(|json| {
                    if state.raw {
                        Ok(json.to_owned())
                    } else {
                        parse_reply_inner(json, true)
                    }
                });
            if state.chunks.try_send(owned).is_err() {
                state.overflow.store(true, Ordering::Release);
            }
        }
        if (state.api.0.litert_lm_stream_chunk_is_final)(chunk) {
            let _ = state.terminal.send(Ok(()));
        }
    }));
    if result.is_err() {
        let _ = state
            .chunks
            .try_send(Err(failure("stream-callback-failed")));
        state.overflow.store(true, Ordering::Release);
        if !chunk.is_null() && (state.api.0.litert_lm_stream_chunk_is_final)(chunk) {
            let _ = state.terminal.send(Err(failure("stream-callback-failed")));
        }
    }
}

pub(super) unsafe fn stream_input_events(
    api: &Arc<Api>,
    chat: &Resource<ffi::LiteRtLmConversation>,
    input: &serde_json::Value,
    consumer: &mut Box<dyn FnMut(ConversationDelta) -> bool + Send>,
    cancel: &Arc<AtomicBool>,
    thinking: bool,
) -> Result<(StreamOutcome, ResponseContent), CoreError> {
    let state = Arc::new(std::sync::Mutex::new(ContentStreamAccumulator::default()));
    let collected = state.clone();
    // The existing callback bridge owns native lifetime/cancellation. Decode
    // copied JSON on the engine thread, not inside the borrowed C callback.
    let mut delivery = std::mem::replace(consumer, Box::new(|_| false));
    let mut accepting = true;
    let mut raw_consumer: Box<dyn FnMut(String) -> bool + Send> = Box::new(move |json| {
        if !accepting {
            return false;
        }
        let events = {
            let mut state = collected.lock().expect("content stream lock");
            match state.push(&json) {
                Ok(events) => events,
                Err(error) => {
                    state.error = Some(error);
                    return false;
                }
            }
        };
        accepting = events.into_iter().all(&mut delivery);
        accepting
    });
    let (outcome, _) =
        stream_input_mode(api, chat, input, &mut raw_consumer, cancel, true, thinking)?;
    let mut state = state
        .lock()
        .map_err(|_| failure("stream-consumer-failed"))?;
    if let Some(error) = state.error.take() {
        return Err(error);
    }
    if outcome == StreamOutcome::Completed && state.content.text.is_empty() {
        return Err(failure("response-empty"));
    }
    Ok((outcome, std::mem::take(&mut state.content)))
}

#[derive(Default)]
pub(super) struct ContentStreamAccumulator {
    pub(super) content: ResponseContent,
    bytes: usize,
    error: Option<CoreError>,
}
impl ContentStreamAccumulator {
    pub(super) fn push(&mut self, json: &str) -> Result<Vec<ConversationDelta>, CoreError> {
        self.bytes = self.bytes.saturating_add(json.len());
        if self.bytes > 1_048_576 {
            return Err(failure("response-size-limit"));
        }
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|_| failure("response-json"))?;
        if value["role"] != "assistant" {
            return Err(failure("response-role"));
        }
        if value.get("tool_calls").is_some_and(|calls| {
            !calls.is_null() && calls.as_array().is_none_or(|calls| !calls.is_empty())
        }) {
            return Err(failure("tool-response-requires-tool-conversation"));
        }
        let delta = response_content(&value, true)?;
        let mut events = Vec::with_capacity(2);
        if !delta.reasoning.is_empty() {
            self.content.reasoning.push_str(&delta.reasoning);
            events.push(ConversationDelta::Reasoning(delta.reasoning));
        }
        if !delta.text.is_empty() {
            self.content.text.push_str(&delta.text);
            events.push(ConversationDelta::Text(delta.text));
        }
        Ok(events)
    }
}

pub(super) fn request_template_context(api: &Api, thinking: bool, streamed: bool) -> CString {
    if api.4 {
        let diagnostic =
            format!("[Omnix][turn-config] thinkingSent={thinking} streamed={streamed}");
        log::info!("{diagnostic}");
        #[cfg(windows)]
        if !log::log_enabled!(log::Level::Info) {
            eprintln!("{diagnostic}");
        }
    }
    CString::new(serde_json::json!({"enable_thinking": thinking}).to_string()).unwrap()
}

pub(super) unsafe fn stream_input_mode(
    api: &Arc<Api>,
    chat: &Resource<ffi::LiteRtLmConversation>,
    input: &serde_json::Value,
    consumer: &mut Box<dyn FnMut(String) -> bool + Send>,
    cancel: &Arc<AtomicBool>,
    raw: bool,
    thinking: bool,
) -> Result<(StreamOutcome, String), CoreError> {
    let (tx, chunks) = mpsc::sync_channel(64);
    let (terminal_tx, terminal) = mpsc::channel();
    let overflow = Arc::new(AtomicBool::new(false));
    let state = Arc::new(CallbackState {
        api: api.clone(),
        chunks: tx,
        terminal: terminal_tx,
        overflow: overflow.clone(),
        raw,
    });
    let pointer = Arc::into_raw(state);
    let encoded = CString::new(input.to_string()).expect("JSON escapes NUL");
    let context = request_template_context(api, thinking, true);
    let status = (api.0.litert_lm_conversation_send_message_stream)(
        chat.0,
        encoded.as_ptr(),
        context.as_ptr(),
        ptr::null(),
        Some(stream_callback),
        pointer.cast_mut().cast(),
    );
    if status != 0 {
        drop(Arc::from_raw(pointer));
        return Err(failure("stream-start-failed"));
    }
    let mut stopped = false;
    let mut output = String::new();
    let mut parse_error = None;
    // Never release callback state/conversation merely on timeout. Only an
    // upstream terminal callback establishes the end of callback delivery.
    let result = loop {
        for item in chunks.try_iter() {
            match item {
                Ok(delta) => {
                    if !raw {
                        output.push_str(&delta);
                    }
                    if !stopped && !delta.is_empty() {
                        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            consumer(delta)
                        })) {
                            Ok(true) => {}
                            Ok(false) => cancel.store(true, Ordering::Release),
                            Err(_) => {
                                parse_error = Some(failure("stream-consumer-failed"));
                                cancel.store(true, Ordering::Release);
                            }
                        }
                    }
                }
                Err(error) => {
                    if !compaction::input_limit(&error) {
                        cancel.store(true, Ordering::Release);
                    }
                    parse_error = Some(error);
                }
            }
        }
        match terminal.try_recv() {
            Ok(result) => break result,
            Err(mpsc::TryRecvError::Disconnected) => break Err(failure("stream-terminal-missing")),
            Err(mpsc::TryRecvError::Empty) => {}
        }
        if !stopped
            && (parse_error.is_some()
                || cancel.load(Ordering::Acquire)
                || overflow.load(Ordering::Acquire))
        {
            stopped = true;
            (api.0.litert_lm_conversation_cancel_process)(chat.0);
        }
        thread::sleep(Duration::from_millis(2));
    };
    // Drain chunks produced just before the terminal notification.
    for item in chunks.try_iter() {
        match item {
            Ok(delta) => {
                if !raw {
                    output.push_str(&delta);
                }
                if !stopped && !delta.is_empty() {
                    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| consumer(delta)))
                    {
                        Ok(true) => {}
                        Ok(false) => {
                            cancel.store(true, Ordering::Release);
                            stopped = true;
                        }
                        Err(_) => {
                            parse_error = Some(failure("stream-consumer-failed"));
                        }
                    }
                }
            }
            Err(error) => {
                parse_error = Some(error);
            }
        }
    }
    drop(Arc::from_raw(pointer));
    if overflow.load(Ordering::Acquire) {
        return Err(failure("stream-consumer-too-slow"));
    }
    if let Some(error) = parse_error {
        return Err(error);
    }
    if stopped {
        return Ok((StreamOutcome::Cancelled, output));
    }
    result?;
    if output.is_empty() && !raw {
        return Err(failure("response-empty"));
    }
    if let Some(performance) = api.5 {
        performance.report(chat.0);
    }
    Ok((StreamOutcome::Completed, output))
}

// Upstream emits parsed tool calls alongside ordinary content deltas.
// Accumulate complete calls for the finished turn; never execute fragments.
#[derive(Default)]
pub(super) struct ToolStreamAccumulator {
    pub(super) text: String,
    pub(super) reasoning: String,
    pub(super) calls: Vec<serde_json::Value>,
    bytes: usize,
    error: Option<CoreError>,
}
impl ToolStreamAccumulator {
    #[cfg(test)]
    pub(super) fn push(&mut self, json: &str) -> Result<String, CoreError> {
        Ok(self
            .push_events(json)?
            .into_iter()
            .filter_map(|event| match event {
                ConversationDelta::Text(text) => Some(text),
                ConversationDelta::Reasoning(_) | ConversationDelta::Progress(_) => None,
            })
            .collect())
    }
    pub(super) fn push_events(&mut self, json: &str) -> Result<Vec<ConversationDelta>, CoreError> {
        self.bytes = self.bytes.saturating_add(json.len());
        if self.bytes > 1_048_576 {
            return Err(failure("response-size-limit"));
        }
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|_| failure("response-json"))?;
        if value["role"] != "assistant" {
            return Err(failure("response-role"));
        }
        let delta = response_content(&value, true)?;
        if let Some(calls) = value.get("tool_calls").filter(|v| !v.is_null()) {
            self.calls.extend(
                calls
                    .as_array()
                    .ok_or_else(|| failure("response-tool-calls"))?
                    .iter()
                    .cloned(),
            );
            if self.calls.len() > 16 {
                return Err(failure("tool-call-count-limit"));
            }
        }
        let mut events = Vec::with_capacity(2);
        if !delta.reasoning.is_empty() {
            self.reasoning.push_str(&delta.reasoning);
            events.push(ConversationDelta::Reasoning(delta.reasoning));
        }
        if !delta.text.is_empty() {
            self.text.push_str(&delta.text);
            events.push(ConversationDelta::Text(delta.text));
        }
        Ok(events)
    }
    pub(super) fn message(&self) -> serde_json::Value {
        let mut message = serde_json::json!({"role":"assistant", "content":[{"type":"text","text":self.text}], "tool_calls":self.calls});
        if !self.reasoning.is_empty() {
            message["reasoning_content"] = serde_json::json!(self.reasoning);
        }
        message
    }
}
pub(super) unsafe fn stream_tool_input(
    api: &Arc<Api>,
    chat: &Resource<ffi::LiteRtLmConversation>,
    input: &serde_json::Value,
    mut consumer: Box<dyn FnMut(ConversationDelta) -> bool + Send>,
    cancel: &Arc<AtomicBool>,
    thinking: bool,
) -> Result<serde_json::Value, CoreError> {
    let started = std::time::Instant::now();
    let diagnostics = api.4;
    let mut first_delta = true;
    let accumulator = Arc::new(std::sync::Mutex::new(ToolStreamAccumulator::default()));
    let shared = accumulator.clone();
    let mut accepting = true;
    let mut raw_consumer: Box<dyn FnMut(String) -> bool + Send> = Box::new(move |chunk| {
        if !accepting {
            return false;
        }
        let events = {
            let mut state = shared.lock().expect("single streaming consumer");
            match state.push_events(&chunk) {
                Ok(events) => events,
                Err(error) => {
                    state.error = Some(error);
                    accepting = false;
                    return false;
                }
            }
        };
        if first_delta && !events.is_empty() {
            first_delta = false;
            if diagnostics {
                log::info!(
                    "[Omnix][turn-perf] stage=first-native-delta elapsedMs={}",
                    started.elapsed().as_millis()
                );
            }
        }
        accepting = events.into_iter().all(&mut consumer);
        accepting
    });
    let (outcome, _) =
        stream_input_mode(api, chat, input, &mut raw_consumer, cancel, true, thinking)?;
    let mut state = accumulator
        .lock()
        .map_err(|_| failure("stream-consumer-failed"))?;
    if let Some(error) = state.error.take() {
        return Err(error);
    }
    if outcome == StreamOutcome::Cancelled || cancel.load(Ordering::Acquire) {
        return Err(failure("generation-cancelled"));
    }
    Ok(state.message())
}

pub(super) unsafe fn send_raw(
    api: &Api,
    chat: &Resource<ffi::LiteRtLmConversation>,
    input: &serde_json::Value,
    thinking: bool,
) -> Result<serde_json::Value, CoreError> {
    let context = request_template_context(api, thinking, false);
    let response = Resource::new(
        (api.0.litert_lm_conversation_send_message)(
            chat.0,
            CString::new(input.to_string())
                .expect("JSON escapes NUL")
                .as_ptr(),
            context.as_ptr(),
            ptr::null(),
        ),
        api.0.litert_lm_json_response_delete,
        "generation-failed",
    )?;
    let string = (api.0.litert_lm_json_response_get_string)(response.0);
    if string.is_null() {
        return Err(failure("response-missing"));
    }
    let json = CStr::from_ptr(string)
        .to_str()
        .map_err(|_| failure("response-encoding"))?;
    if json.len() > 1_048_576 {
        return Err(failure("response-size-limit"));
    }
    let response = serde_json::from_str(json).map_err(|_| failure("response-json"))?;
    if let Some(performance) = api.5 {
        performance.report(chat.0);
    }
    Ok(response)
}
