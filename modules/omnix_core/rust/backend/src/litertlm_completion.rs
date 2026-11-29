//! Detect native KV-cache exhaustion and optionally finish text without tool replay.
use super::*;

pub(super) const LIMIT: &str = "context-window-exhausted-during-generation";
const FULL: &str = "_omnixContextFull";
const CONTINUE: &str = "Continue the unfinished assistant response from exactly where it stopped, including the unfinished sentence. Its text is already visible to the user: do not restart its paragraph, title, markdown separators or introduction. Output only new remaining text. This is internal continuation, not a new topic or a request to discuss context management. Do not perform any device action or claim any new action succeeded.";

pub(super) unsafe fn mark(
    api: &Api,
    chat: &Resource<ffi::LiteRtLmConversation>,
    tokens: u32,
    mut response: serde_json::Value,
) -> Result<serde_json::Value, CoreError> {
    let started = std::time::Instant::now();
    let used = (api.0.litert_lm_conversation_get_token_count)(chat.0);
    if used < 0 {
        return Err(failure("context-usage-unavailable:litertlm"));
    }
    let diagnostic = format!(
        "[Omnix][context] used={used} capacity={tokens} countReadUs={}",
        started.elapsed().as_micros()
    );
    log::info!("{diagnostic}");
    // Android installs a Rust log sink; a Windows Flutter runner may not.
    // Mirror only opted-in diagnostics when no info-level sink is active.
    #[cfg(windows)]
    if api.4 && !log::log_enabled!(log::Level::Info) {
        eprintln!("{diagnostic}");
    }
    response[FULL] = serde_json::json!(used as u32 >= tokens);
    Ok(response)
}

pub(super) unsafe fn generate(
    api: &Arc<Api>,
    chat: &Resource<ffi::LiteRtLmConversation>,
    tokens: u32,
    input: &serde_json::Value,
    consumer: Box<dyn FnMut(ConversationDelta) -> bool + Send>,
    cancel: &Arc<AtomicBool>,
    thinking: bool,
) -> Result<serde_json::Value, CoreError> {
    mark(
        api,
        chat,
        tokens,
        stream_tool_input(api, chat, input, consumer, cancel, thinking)?,
    )
}

pub(super) unsafe fn send(
    api: &Arc<Api>,
    chat: &Resource<ffi::LiteRtLmConversation>,
    tokens: u32,
    input: &serde_json::Value,
    thinking: bool,
) -> Result<serde_json::Value, CoreError> {
    mark(api, chat, tokens, send_raw(api, chat, input, thinking)?)
}

pub(super) fn incomplete(response: &mut serde_json::Value) -> bool {
    response
        .as_object_mut()
        .and_then(|object| object.remove(FULL))
        == Some(serde_json::json!(true))
}

fn append_text(
    partial: &mut serde_json::Value,
    continuation: &serde_json::Value,
) -> Result<(), CoreError> {
    // A completion-only conversation has no tools. Reject unexpected calls,
    // including any incomplete call buffered before the capacity boundary.
    for response in [&*partial, continuation] {
        if response["tool_calls"]
            .as_array()
            .is_some_and(|calls| !calls.is_empty())
        {
            return Err(failure("context-continuation-tool-call-unsupported"));
        }
    }
    let mut content = response_content(partial, false)?;
    let next = response_content(continuation, false)?;
    content.text.push_str(&next.text);
    content.reasoning.push_str(&next.reasoning);
    *partial = serde_json::json!({"role":"assistant", "content":[{"type":"text", "text":content.text}], "reasoning_content":content.reasoning});
    Ok(())
}

fn finish_text(
    mut output: serde_json::Value,
    enabled: bool,
    cancel: &AtomicBool,
    mut resume: impl FnMut(&serde_json::Value, usize) -> Result<serde_json::Value, CoreError>,
) -> Result<serde_json::Value, CoreError> {
    let mut full = incomplete(&mut output);
    // No implicit retries without an actual native capacity boundary.
    for index in 0..2 {
        if !full {
            return Ok(output);
        }
        if cancel.load(Ordering::Acquire) {
            return Err(failure("generation-cancelled"));
        }
        if !enabled {
            return Err(failure(LIMIT));
        }
        if response_content(&output, false)?.text.is_empty() {
            // There is no visible answer to continue. A truncated reasoning or
            // tool-call turn must not be converted into a completed text reply.
            return Err(failure(LIMIT));
        }
        append_text(
            &mut output,
            &serde_json::json!({"role":"assistant","content":[]}),
        )?;
        let mut next = resume(&output, index)?;
        full = incomplete(&mut next);
        append_text(&mut output, &next)?;
    }
    if full {
        Err(failure(LIMIT))
    } else {
        Ok(output)
    }
}

impl ChatState {
    #[allow(clippy::too_many_arguments)] // Keep the runtime resources and cancellation explicit.
    pub(super) unsafe fn with_completion(
        &mut self,
        api: &Arc<Api>,
        engine: &Resource<ffi::LiteRtLmEngine>,
        tokens: u32,
        cancel: &Arc<AtomicBool>,
        emitted: &AtomicBool,
        input: &serde_json::Value,
        consumer: Box<dyn FnMut(ConversationDelta) -> bool + Send>,
        mut attempt: impl FnMut(
            &Resource<ffi::LiteRtLmConversation>,
        ) -> Result<serde_json::Value, CoreError>,
    ) -> Result<serde_json::Value, CoreError> {
        let delivery = compaction::Delivery::new(consumer);
        let pending_result = !self.pending.is_empty();
        let recover_planning = self.compaction && pending_result;
        let output =
            self.with_compaction(api, engine, tokens, cancel, emitted, &delivery, |live| {
                let raw = attempt(live)?;
                if recover_planning && unfinished_planning(&raw)? {
                    // No answer or executable call was completed. Re-admit the
                    // recorded history and the same supplied tool result. The
                    // compaction path has no access to a host executor.
                    return Err(failure(LIMIT));
                }
                Ok(raw)
            })?;
        // Two model-only continuations maximum. No host executor is reachable
        // here, and no heuristic token estimate or punctuation test is used.
        finish_text(output, self.compaction, cancel, |output, index| {
            let mut source = self.history.clone();
            source.push(input.clone());
            source.push(output.clone());
            self.live.take();
            let mut candidate = if source
                .iter()
                .filter(|message| message["role"] == "user")
                .count()
                < 2
            {
                // There is no older turn to summarize. Removing declarations
                // can still free space for text, without losing current input.
                source
            } else {
                compaction::compact_history_for_input(&source, true, |data| {
                    delivery.phase(RecoveryPhase::SummarizingContext, cancel)?;
                    if cancel.load(Ordering::Acquire) {
                        return Err(failure("generation-cancelled"));
                    }
                    let mut options = self.options.clone();
                    options.system_prompt = Some(compaction::SUMMARY_INSTRUCTIONS.into());
                    options.thinking = false;
                    options.max_output_tokens = compaction::SUMMARY_OUTPUT_TOKENS.min(tokens / 4);
                    let summary = open_chat(api, engine, tokens, options, &[], &[])?;
                    let response = generate(
                        api,
                        &summary,
                        tokens,
                        &encode_input(&CoreMessage::text(compaction::summary_input_text(&data))),
                        Box::new(|_| true),
                        cancel,
                        false,
                    )?;
                    let mut response = response;
                    if incomplete(&mut response) {
                        return Err(failure(LIMIT));
                    }
                    Ok(response_content(&response, false)?.text)
                })?
            };
            delivery.phase(RecoveryPhase::RestoringContext, cancel)?;
            let live = open_chat_with_prefill(
                api,
                engine,
                tokens,
                self.options.clone(),
                &candidate,
                &[],
                false,
            )?;
            delivery.phase(RecoveryPhase::ResumingResponse, cancel)?;
            let next_input = encode_input(&CoreMessage::text(CONTINUE));
            let join = Arc::new(std::sync::Mutex::new(continuation::Joiner::new(
                &response_content(output, false)?.text,
            )));
            let shared = join.clone();
            let mut deliver = delivery.consumer();
            let mut next = generate(
                api,
                &live,
                tokens,
                &next_input,
                Box::new(move |event| match event {
                    ConversationDelta::Text(text) => {
                        let text = shared.lock().expect("continuation text").push(&text);
                        text.is_empty() || deliver(ConversationDelta::Text(text))
                    }
                    event => deliver(event),
                }),
                cancel,
                self.options.thinking,
            )?;
            let mut join = join.lock().map_err(|_| failure("stream-consumer-failed"))?;
            let tail = join.finish();
            if !tail.is_empty() && !(delivery.consumer())(ConversationDelta::Text(tail)) {
                cancel.store(true, Ordering::Release);
                return Err(failure("generation-cancelled"));
            }
            if join.text.is_empty() {
                return Err(failure("context-continuation-no-progress"));
            }
            next["content"] = serde_json::json!([{"type":"text","text":join.text}]);
            // Retain the compacted older context, not synthetic continuation
            // prompts or duplicate partial turns. The caller commits input +
            // combined answer exactly once. Rebuild the native cache next time.
            candidate.truncate(candidate.len() - 2);
            self.history = candidate;
            self.history_bytes = self
                .history
                .iter()
                .map(|value| value.to_string().len())
                .sum();
            self.stopped = false;
            log::info!("[Omnix][context] text continuation={}", index + 1);
            Ok(next)
        })
    }
}

fn unfinished_planning(raw: &serde_json::Value) -> Result<bool, CoreError> {
    Ok(raw[FULL] == true
        && response_content(raw, false)?.text.is_empty()
        && raw["tool_calls"]
            .as_array()
            .is_none_or(|calls| calls.is_empty()))
}

#[cfg(test)]
#[path = "litertlm_completion_tests.rs"]
pub(super) mod native_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_capacity_limited_planning_without_text_or_calls_is_recoverable() {
        let raw = serde_json::json!({"role":"assistant","content":[],"reasoning_content":"planning",FULL:true});
        assert!(unfinished_planning(&raw).unwrap());
        let mut with_text = raw.clone();
        with_text["content"] = serde_json::json!([{"type":"text","text":"Visible answer"}]);
        assert!(!unfinished_planning(&with_text).unwrap());
        let mut with_call = raw.clone();
        with_call["tool_calls"] = serde_json::json!([{"id":"one","type":"function","function":{"name":"act","arguments":{}}}]);
        assert!(!unfinished_planning(&with_call).unwrap());
        let mut ordinary = raw;
        ordinary[FULL] = serde_json::json!(false);
        assert!(!unfinished_planning(&ordinary).unwrap());
    }
    fn text(value: &str, full: bool) -> serde_json::Value {
        serde_json::json!({"role":"assistant", "content":[{"type":"text","text":value}], FULL: full})
    }
    #[test]
    fn ordinary_short_or_unfinished_looking_answers_are_not_retried() {
        for value in ["Hello!", "A soft,", ""] {
            let result = finish_text(text(value, false), true, &AtomicBool::new(false), |_, _| {
                panic!("No limit was observed")
            });
            assert_eq!(
                response_content(&result.unwrap(), false).unwrap().text,
                value
            );
        }
    }
    #[test]
    fn default_off_reports_capacity_instead_of_claiming_completion() {
        let result = finish_text(
            text("partial", true),
            false,
            &AtomicBool::new(false),
            |_, _| panic!("Opt-in required"),
        );
        assert_eq!(result.unwrap_err(), failure(LIMIT));
    }
    #[test]
    fn partial_response_is_kept_once_and_two_continuations_are_bounded() {
        let mut calls = 0;
        let result = finish_text(
            text("one", true),
            true,
            &AtomicBool::new(false),
            |partial, index| {
                calls += 1;
                assert!(partial.get(FULL).is_none());
                assert_eq!(
                    response_content(partial, false).unwrap().text,
                    if index == 0 { "one" } else { "onetwo" }
                );
                Ok(text(if index == 0 { "two" } else { "three" }, index == 0))
            },
        )
        .unwrap();
        assert_eq!(calls, 2);
        assert_eq!(
            response_content(&result, false).unwrap().text,
            "onetwothree"
        );
        let mut calls = 0;
        assert_eq!(
            finish_text(text("one", true), true, &AtomicBool::new(false), |_, _| {
                calls += 1;
                Ok(text("still unfinished", true))
            })
            .unwrap_err(),
            failure(LIMIT)
        );
        assert_eq!(calls, 2);
    }
    #[test]
    fn cancellation_or_failed_continuation_never_creates_extra_attempts() {
        let cancel = AtomicBool::new(false);
        let result = finish_text(text("one", true), true, &cancel, |_, index| {
            assert_eq!(index, 0);
            cancel.store(true, Ordering::Release);
            Ok(text("two", true))
        });
        assert_eq!(result.unwrap_err(), failure("generation-cancelled"));
        let result = finish_text(
            text("one", true),
            true,
            &AtomicBool::new(false),
            |_, index| {
                assert_eq!(index, 0);
                Err(failure("device-lost"))
            },
        );
        assert_eq!(result.unwrap_err(), failure("device-lost"));
    }
    #[test]
    fn capacity_boundary_with_a_tool_call_is_never_executed_or_resumed() {
        let mut output = text("partial", true);
        output["tool_calls"] = serde_json::json!([{"function":{"name":"effect"}}]);
        assert_eq!(
            finish_text(output, true, &AtomicBool::new(false), |_, _| panic!(
                "No dispatch"
            ))
            .unwrap_err(),
            failure("context-continuation-tool-call-unsupported")
        );
    }
    #[test]
    fn capacity_without_visible_text_is_not_a_text_continuation() {
        assert_eq!(
            finish_text(
                text("", true),
                true,
                &AtomicBool::new(false),
                |_, _| panic!("No visible answer to resume")
            )
            .unwrap_err(),
            failure(LIMIT)
        );
    }
    #[test]
    fn actual_native_cache_counts_determine_exhaustion_and_missing_usage_is_an_error() {
        unsafe extern "C" fn count(chat: *mut ffi::LiteRtLmConversation) -> i32 {
            *chat.cast::<i32>()
        }
        unsafe extern "C" fn no_delete(_: *mut ffi::LiteRtLmConversation) {}
        let path = LiteRtLmProvider::bundled_library_path().unwrap();
        let mut native = unsafe { ffi::LiteRtLm::new(path) }.unwrap();
        native.litert_lm_conversation_get_token_count = count;
        let api = Api(Arc::new(native), None, false, None, false, None, None, None);
        for used in [0, 4095, 4096, 4097, -1] {
            let mut used = used;
            let chat = Resource((&mut used as *mut i32).cast(), no_delete);
            let result = unsafe { mark(&api, &chat, 4096, text("response", false)) };
            if used < 0 {
                assert_eq!(
                    result.unwrap_err(),
                    failure("context-usage-unavailable:litertlm")
                );
            } else {
                assert_eq!(incomplete(&mut result.unwrap()), used >= 4096);
            }
        }
    }
    #[test]
    fn completion_marker_is_explicit_and_never_part_of_saved_history() {
        let mut raw = serde_json::json!({"role":"assistant", FULL:true});
        assert!(incomplete(&mut raw));
        assert!(raw.get(FULL).is_none());
        assert!(!incomplete(&mut raw));
    }
    #[test]
    fn continuation_preserves_partial_text_and_rejects_actions() {
        let mut raw =
            serde_json::json!({"role":"assistant","content":[{"type":"text","text":"a soft,"}]});
        let next = serde_json::json!({"role":"assistant","content":[{"type":"text","text":" warm blanket."}]});
        append_text(&mut raw, &next).unwrap();
        assert_eq!(
            response_content(&raw, false).unwrap().text,
            "a soft, warm blanket."
        );
        let call = serde_json::json!({"tool_calls":[{"function":{"name":"effect"}}]});
        assert!(append_text(&mut raw, &call).is_err());
        assert!(append_text(&mut call.clone(), &next).is_err());
    }
}
