//! Dart exports for the shared Rust agent host.
use super::input::{into_host, InteractionInputPart};
use crate::frb_generated::StreamSink;

pub fn agent_stream(agent_id: u64, text: String, sink: StreamSink<String>) -> Result<(), String> {
    stream(agent_id, Some(text), None, sink)
}

pub fn agent_message_stream(
    agent_id: u64,
    parts: Vec<InteractionInputPart>,
    sink: StreamSink<String>,
) -> Result<(), String> {
    stream(agent_id, None, Some(parts), sink)
}

fn stream(
    agent_id: u64,
    text: Option<String>,
    parts: Option<Vec<InteractionInputPart>>,
    sink: StreamSink<String>,
) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let updates = sink.clone();
        if let Err(error) = engine::api::agent::agent_stream_inner(
            agent_id,
            text,
            parts.map(into_host),
            move |event| updates.add(event).is_ok(),
        ) {
            // The launcher does not propagate its task future's error to the stream.
            let _ = sink.add(serde_json::json!({"kind":"failed","text":error}).to_string());
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (agent_id, text, parts.map(into_host));
        let _ = sink.add(
            serde_json::json!({"kind":"failed","text":"Native agent is not selected"}).to_string(),
        );
    }
    Ok(())
}

pub fn agent_configure_compaction(agent_id: u64, enabled: bool) -> Result<(), String> {
    engine::api::agent::agent_configure_compaction(agent_id, enabled)
}

pub fn agent_configure_context(
    agent_id: u64,
    enabled: bool,
    safety_margin: u32,
) -> Result<(), String> {
    engine::api::agent::agent_configure_context(agent_id, enabled, safety_margin)
}

pub fn agent_context_usage(agent_id: u64) -> Result<String, String> {
    engine::api::agent::agent_context_usage(agent_id)
}

pub fn agent_checkpoint(
    agent_id: u64,
    checkpoint: Option<String>,
    thinking: Option<bool>,
) -> Result<String, String> {
    engine::api::agent::agent_checkpoint(agent_id, checkpoint, thinking)
}

pub fn agent_open(
    engine_id: u64,
    model_path: String,
    instructions: Option<String>,
    max_output_tokens: u32,
) -> Result<u64, String> {
    engine::api::agent::agent_open(engine_id, model_path, instructions, max_output_tokens)
}

pub fn agent_reconfigure(
    agent_id: u64,
    max_output_tokens: u32,
    sampling_json: Option<String>,
) -> Result<(), String> {
    engine::api::agent::agent_reconfigure(agent_id, max_output_tokens, sampling_json)
}

pub fn agent_set_thinking(agent_id: u64, enabled: bool) -> Result<(), String> {
    engine::api::agent::agent_set_thinking(agent_id, enabled)
}

pub fn agent_set_tools_enabled(agent_id: u64, enabled: bool) -> Result<(), String> {
    engine::api::agent::agent_set_tools_enabled(agent_id, enabled)
}

pub fn agent_import_chat_history(agent_id: u64, history: String) -> Result<(), String> {
    engine::api::agent::agent_import_chat_history(agent_id, history)
}

pub fn agent_open_with_email_drafts(
    engine_id: u64,
    model_path: String,
    instructions: Option<String>,
    max_output_tokens: u32,
) -> Result<u64, String> {
    engine::api::agent::agent_open_with_email_drafts(
        engine_id,
        model_path,
        instructions,
        max_output_tokens,
    )
}

pub fn agent_run(agent_id: u64, text: String) -> Result<String, String> {
    engine::api::agent::agent_run(agent_id, text)
}

#[flutter_rust_bridge::frb(sync)]
pub fn agent_prepare(agent_id: u64) -> Result<(), String> {
    engine::api::agent::agent_prepare(agent_id)
}

#[flutter_rust_bridge::frb(sync)]
pub fn agent_cancel(agent_id: u64) -> Result<(), String> {
    engine::api::agent::agent_cancel(agent_id)
}

pub fn agent_close(agent_id: u64) -> Result<(), String> {
    engine::api::agent::agent_close(agent_id)
}
