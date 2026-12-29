// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Native conversation state, suspension and restoration.

use super::*;

// Called only on the engine's owning thread, between completed native turns.
pub(super) fn prepare_restored_chat(
    chats: &mut BTreeMap<u64, ChatState>,
    selected: u64,
    api: &Arc<Api>,
    engine: &Resource<ffi::LiteRtLmEngine>,
    tokens: u32,
) -> Result<(), CoreError> {
    if !chats.contains_key(&selected) {
        return Err(failure("conversation-closed"));
    }
    suspend_other_chats(chats, selected);
    unsafe {
        chats
            .get_mut(&selected)
            .unwrap()
            .prepare_restored(api, engine, tokens)
    }
}

// Called only on the engine's owning thread, between completed native turns.
pub(super) fn prepare_selected_chat(
    chats: &mut BTreeMap<u64, ChatState>,
    selected: u64,
    api: &Api,
    engine: &Resource<ffi::LiteRtLmEngine>,
    tokens: u32,
) -> Result<(), CoreError> {
    if !chats.contains_key(&selected) {
        return Err(failure("conversation-closed"));
    }
    suspend_other_chats(chats, selected);
    unsafe {
        chats
            .get_mut(&selected)
            .unwrap()
            .recover(api, engine, tokens)
    }
}

// Called only on the engine's owning thread, between completed native turns.
// Logical histories (including owned media) survive, but at most one native
// conversation occupies the engine. Replay never mixes two chat histories.
pub(super) fn suspend_other_chats(chats: &mut BTreeMap<u64, ChatState>, selected: u64) {
    for (id, chat) in chats.iter_mut() {
        if *id != selected {
            chat.live.take();
        }
    }
}

pub(super) fn validate_open(
    active: usize,
    tokens: u32,
    options: &ConversationOptions,
) -> Result<(), CoreError> {
    if let Some(sampling) = &options.sampling {
        sampling.validate()?;
    }
    if options.max_output_tokens == 0 || options.max_output_tokens > tokens {
        return Err(CoreError::InvalidRequest);
    }
    // Bound retained logical histories. This is not a hardware memory budget.
    if active >= 16 {
        return Err(failure("conversation-count-limit"));
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn message(role: &str, text: &str) -> CString {
    CString::new(
        serde_json::json!({"role":role,"content":[{"type":"text","text":text}]}).to_string(),
    )
    .expect("JSON escapes embedded NUL bytes")
}

pub(super) fn system_message(text: &str) -> CString {
    // The C API wraps this content in its own system-role message.
    CString::new(serde_json::to_string(text).expect("strings serialize as JSON"))
        .expect("JSON escapes embedded NUL bytes")
}

pub(super) fn encoder_backend(
    modalities: &std::collections::BTreeSet<InputModality>,
    modality: InputModality,
) -> *const std::ffi::c_char {
    if modalities.contains(&modality) {
        c"cpu".as_ptr()
    } else {
        ptr::null()
    }
}

pub(super) fn encode_input(message: &CoreMessage) -> serde_json::Value {
    let parts: Vec<_> = message.parts.iter().map(|part| match part {
        MessagePart::Text(text) => serde_json::json!({"type":"text", "text":text}),
        MessagePart::Image(bytes) => serde_json::json!({"type":"image", "blob":base64::engine::general_purpose::STANDARD.encode(bytes)}),
        MessagePart::Audio(bytes) => serde_json::json!({"type":"audio", "blob":base64::engine::general_purpose::STANDARD.encode(bytes)}),
    }).collect();
    serde_json::json!({"role":"user", "content":parts})
}

pub(super) unsafe fn open_chat(
    api: &Api,
    engine: &Resource<ffi::LiteRtLmEngine>,
    tokens: u32,
    options: ConversationOptions,
    history: &[serde_json::Value],
    tools: &[ToolDefinition],
) -> Result<Resource<ffi::LiteRtLmConversation>, CoreError> {
    open_chat_with_prefill(api, engine, tokens, options, history, tools, api.2)
}

// Restored context can be deferred to the first admitted input so that native
// capacity errors use the streaming status channel rather than a null handle.
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn open_chat_with_prefill(
    api: &Api,
    engine: &Resource<ffi::LiteRtLmEngine>,
    tokens: u32,
    options: ConversationOptions,
    history: &[serde_json::Value],
    tools: &[ToolDefinition],
    prefill: bool,
) -> Result<Resource<ffi::LiteRtLmConversation>, CoreError> {
    if let Some(sampling) = &options.sampling {
        sampling.validate()?;
    }
    if options.max_output_tokens == 0 || options.max_output_tokens > tokens {
        return Err(CoreError::InvalidRequest);
    }
    let session = Resource::new(
        (api.0.litert_lm_session_config_create)(),
        api.0.litert_lm_session_config_delete,
        "session-config-create",
    )?;
    (api.0.litert_lm_session_config_set_max_output_tokens)(
        session.0,
        options.max_output_tokens as i32,
    );
    let sampler = if let Some(sampling) = &options.sampling {
        // The bundled Windows backend rejects the dedicated greedy sampler.
        // A single candidate gives greedy decoding without dividing by zero.
        let (temperature, top_k, top_p) = if sampling.temperature == 0.0 {
            (1.0, 1, 1.0)
        } else {
            (sampling.temperature, sampling.top_k as i32, sampling.top_p)
        };
        let params = Resource::new(
            (api.0.litert_lm_sampler_params_create)(2),
            api.0.litert_lm_sampler_params_delete,
            "sampler-create",
        )?;
        (api.0.litert_lm_sampler_params_set_temperature)(params.0, temperature);
        (api.0.litert_lm_sampler_params_set_top_k)(params.0, top_k);
        (api.0.litert_lm_sampler_params_set_top_p)(params.0, top_p);
        (api.0.litert_lm_sampler_params_set_seed)(params.0, sampling.seed as i32);
        (api.0.litert_lm_session_config_set_sampler_params)(session.0, params.0);
        Some(params)
    } else {
        None
    };
    // Keep sampler parameters alive until native configuration/conversation
    // creation has consumed them, rather than assuming a borrowed C lifetime.
    let _sampler = sampler;
    let config = Resource::new(
        (api.0.litert_lm_conversation_config_create)(),
        api.0.litert_lm_conversation_config_delete,
        "conversation-config-create",
    )?;
    if let Some(set_prefill) = api.1 {
        set_prefill(config.0, prefill);
    } else if prefill {
        return Err(failure("prefill-on-init-unsupported:litertlm"));
    }
    (api.0.litert_lm_conversation_config_set_session_config)(config.0, session.0);
    if !tools.is_empty() {
        let declarations: Vec<_> = tools.iter().map(|tool| serde_json::json!({"type":"function","function":{"name":tool.name,"description":tool.description,"parameters":tool.parameters}})).collect();
        let json = CString::new(serde_json::to_string(&declarations).unwrap()).unwrap();
        (api.0.litert_lm_conversation_config_set_tools)(config.0, json.as_ptr());
    }
    // Native tool conversations constrain generation; host validation and
    // authorization remain independent checks before execution.
    (api.0
        .litert_lm_conversation_config_set_enable_constrained_decoding)(
        config.0,
        constrained_tool_decoding(tools),
    );
    let thinking = Resource::new(
        (api.0.litert_lm_thinking_config_create)(),
        api.0.litert_lm_thinking_config_delete,
        "thinking-config-create",
    )?;
    (api.0.litert_lm_thinking_config_set_enable_thinking)(thinking.0, options.thinking);
    (api.0.litert_lm_conversation_config_set_thinking_config)(config.0, thinking.0);
    // Template flags and runtime reasoning configuration are separate inputs.
    // An omitted enable_thinking key can select a model template's own default.
    let template_context =
        CString::new(serde_json::json!({"enable_thinking": options.thinking}).to_string())
            .expect("JSON escapes NUL");
    (api.0.litert_lm_conversation_config_set_extra_context)(config.0, template_context.as_ptr());
    if let Some(system) = options.system_prompt {
        (api.0.litert_lm_conversation_config_set_system_message)(
            config.0,
            system_message(&system).as_ptr(),
        );
    }
    if !history.is_empty() {
        let messages = CString::new(serde_json::Value::Array(history.to_vec()).to_string())
            .expect("JSON escapes NUL");
        (api.0.litert_lm_conversation_config_set_messages)(config.0, messages.as_ptr());
    }
    let started = std::time::Instant::now();
    let conversation = Resource::new(
        (api.0.litert_lm_conversation_create)(engine.0, config.0),
        api.0.litert_lm_conversation_delete,
        "conversation-create",
    );
    initialization_timing(api, "conversation-create", started);
    if let (Ok(conversation), Some(performance)) = (&conversation, api.5) {
        performance.report_prefill(conversation.0);
    }
    conversation
}

pub(super) struct ChatState {
    pub(super) compaction: bool,
    pub(super) live: Option<Resource<ffi::LiteRtLmConversation>>,
    pub(super) options: ConversationOptions,
    pub(super) history: Vec<serde_json::Value>,
    pub(super) stopped: bool,
    pub(super) history_bytes: usize,
    pub(super) tools: Vec<ToolDefinition>,
    pub(super) tools_enabled: bool,
    pub(super) pending: Vec<ToolCall>,
}

pub(super) fn portable_native_history(
    turns: &[crate::history::HistoryTurn],
    supported: &BTreeSet<InputModality>,
) -> Result<Vec<serde_json::Value>, CoreError> {
    crate::history::validate(turns, supported)?;
    Ok(turns.iter().flat_map(|turn| [encode_input(&turn.input), serde_json::json!({
        "role": "assistant", "content": [{"type":"text", "text":turn.assistant_context()}]
    })]).collect())
}

pub(super) fn import_chat_state(
    chat: &mut ChatState,
    history: Vec<serde_json::Value>,
) -> Result<(), CoreError> {
    // Nonempty imports belong to a fresh conversation. An explicit empty
    // transcript clears completed context while preserving settings/catalog.
    if (!chat.history.is_empty() && !history.is_empty()) || !chat.pending.is_empty() || chat.stopped
    {
        return Err(failure("chat-import-requires-fresh-conversation"));
    }
    let snapshot = tool_checkpoint_enabled(&history, &[], &chat.options, true);
    let history = tool_checkpoint_history(&snapshot, &[], &chat.options)?;
    chat.live.take();
    chat.history_bytes = history.iter().map(|m| m.to_string().len()).sum();
    chat.history = history;
    Ok(())
}

pub(super) fn require_context_accounting(
    policy: Option<&working_context::SharedContextPolicy>,
) -> Result<(), CoreError> {
    if policy.is_some() {
        return Err(failure("context-accounting-unsupported:litertlm"));
    }
    Ok(())
}
pub(super) fn validate_tool_switch(chat: &ChatState, enabled: bool) -> Result<(), CoreError> {
    if chat.stopped || !chat.pending.is_empty() {
        return Err(failure("tool-switching-requires-completed-turn"));
    }
    if enabled && chat.tools.is_empty() {
        return Err(failure("tool-switching-requires-supplied-catalog"));
    }
    let snapshot = tool_checkpoint_enabled(
        &chat.history,
        &chat.tools,
        &chat.options,
        chat.tools_enabled,
    );
    tool_checkpoint_history(&snapshot, &chat.tools, &chat.options)?;
    Ok(())
}
pub(super) fn reconfiguration_options(
    chat: &ChatState,
    context: u32,
    output: u32,
    sampling: Option<SamplingOptions>,
) -> Result<ConversationOptions, CoreError> {
    if !chat.pending.is_empty() || chat.stopped {
        return Err(failure("reconfiguration-requires-completed-turn"));
    }
    let mut options = chat.options.clone();
    options.max_output_tokens = output;
    options.sampling = sampling;
    validate_open(0, context, &options)?;
    Ok(options)
}
pub(super) fn thinking_options(
    chat: &ChatState,
    enabled: bool,
) -> Result<ConversationOptions, CoreError> {
    if !chat.pending.is_empty() || chat.stopped {
        return Err(failure("thinking-reconfiguration-requires-completed-turn"));
    }
    let mut options = chat.options.clone();
    options.thinking = enabled;
    Ok(options)
}
impl ChatState {
    pub(super) fn prefill_restored_history(&self, requested: bool) -> bool {
        requested && (!self.compaction || self.history.is_empty())
    }
    pub(super) fn active_tools(&self) -> &[ToolDefinition] {
        if self.tools_enabled {
            &self.tools
        } else {
            &[]
        }
    }
    pub(super) unsafe fn recover(
        &mut self,
        api: &Api,
        engine: &Resource<ffi::LiteRtLmEngine>,
        tokens: u32,
    ) -> Result<(), CoreError> {
        if self.stopped || self.live.is_none() {
            // Delete before recreating: upstream supports one native conversation.
            self.live.take();
            self.live = Some(open_chat_with_prefill(
                api,
                engine,
                tokens,
                self.options.clone(),
                &self.history,
                self.active_tools(),
                self.prefill_restored_history(api.2),
            )?);
            self.stopped = false;
        }
        Ok(())
    }
    pub(super) fn admit(&self, input: &serde_json::Value) -> Result<(), CoreError> {
        if self.history.len() >= 200
            || self.history_bytes.saturating_add(input.to_string().len()) > 64 * 1024 * 1024
        {
            return Err(failure("conversation-history-limit"));
        }
        Ok(())
    }
    #[cfg(test)]
    pub(super) fn record(&mut self, input: serde_json::Value, output: &str) {
        self.record_content(
            input,
            &ResponseContent {
                text: output.to_owned(),
                reasoning: String::new(),
            },
        );
    }
    pub(super) fn record_content(&mut self, input: serde_json::Value, output: &ResponseContent) {
        let mut response =
            serde_json::json!({"role":"assistant","content":[{"type":"text","text":output.text}]});
        if !output.reasoning.is_empty() {
            response["reasoning_content"] = serde_json::json!(output.reasoning);
        }
        self.history_bytes = self
            .history_bytes
            .saturating_add(input.to_string().len())
            .saturating_add(response.to_string().len());
        self.history.push(input);
        self.history.push(response);
    }
}
