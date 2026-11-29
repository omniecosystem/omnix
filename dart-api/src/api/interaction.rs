//! Dart exports for the shared Rust interaction host.
use super::input::{into_host, InteractionInputPart};
use crate::frb_generated::StreamSink;

pub fn interaction_stream(
    session_id: u64,
    text: String,
    sink: StreamSink<String>,
) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        engine::api::interaction::interaction_stream(session_id, text, move |delta| {
            sink.add(delta).is_ok()
        })
    }
    #[cfg(target_arch = "wasm32")]
    {
        drop(sink);
        engine::api::interaction::interaction_stream(session_id, text, |_| false)
    }
}

pub fn interaction_grounded_stream(
    session_id: u64,
    text: String,
    knowledge: String,
    sink: StreamSink<String>,
) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        engine::api::interaction::interaction_grounded_stream(
            session_id,
            text,
            knowledge,
            move |delta| sink.add(delta).is_ok(),
        )
    }
    #[cfg(target_arch = "wasm32")]
    {
        drop(sink);
        engine::api::interaction::interaction_grounded_stream(session_id, text, knowledge, |_| {
            false
        })
    }
}

pub fn interaction_message_stream(
    session_id: u64,
    parts: Vec<InteractionInputPart>,
    knowledge: String,
    sink: StreamSink<String>,
) -> Result<(), String> {
    #[cfg(all(feature = "runtime", not(target_arch = "wasm32")))]
    let result = engine::api::input::message(into_host(parts)).and_then(|message| {
        let updates = sink.clone();
        engine::hosting::stream_message(
            session_id,
            &message,
            engine::hosting::knowledge_policy(&knowledge)?,
            Box::new(move |event| updates.add(event.to_json()).is_ok()),
        )
    });
    #[cfg(not(all(feature = "runtime", not(target_arch = "wasm32"))))]
    let result: Result<(), String> = {
        let _ = (session_id, into_host(parts), knowledge);
        Err("Native Core is not selected".into())
    };
    if let Err(error) = result {
        let _ = sink.add(serde_json::json!({"kind":"failed","text":error}).to_string());
    }
    Ok(())
}

pub fn interaction_execution_snapshot(engine_id: u64) -> Result<String, String> {
    engine::api::interaction::interaction_execution_snapshot(engine_id)
}

pub fn interaction_release_idle_resources(engine_id: u64) -> Result<String, String> {
    engine::api::interaction::interaction_release_idle_resources(engine_id)
}

pub fn interaction_configure_compaction(session_id: u64, enabled: bool) -> Result<(), String> {
    engine::api::interaction::interaction_configure_compaction(session_id, enabled)
}

pub fn interaction_configure_context(
    session_id: u64,
    enabled: bool,
    safety_margin: u32,
) -> Result<(), String> {
    engine::api::interaction::interaction_configure_context(session_id, enabled, safety_margin)
}

pub fn interaction_context_usage(session_id: u64) -> Result<String, String> {
    engine::api::interaction::interaction_context_usage(session_id)
}

#[allow(clippy::too_many_arguments)] // Preserve the existing Dart signature.
pub fn interaction_open_sampled(
    engine_id: u64,
    model_path: String,
    system_prompt: Option<String>,
    max_output_tokens: u32,
    images: bool,
    audio: bool,
    sampling_json: Option<String>,
    thinking: bool,
) -> Result<u64, String> {
    engine::api::interaction::interaction_open_sampled(
        engine_id,
        model_path,
        system_prompt,
        max_output_tokens,
        images,
        audio,
        sampling_json,
        thinking,
    )
}

pub fn interaction_create(
    runtimes: Vec<String>,
    library_path: Option<String>,
    context_tokens: u32,
    execution_json: Option<String>,
    runtime_json: Option<String>,
) -> Result<u64, String> {
    engine::api::interaction::interaction_create(
        runtimes,
        library_path,
        context_tokens,
        execution_json,
        runtime_json,
    )
}

pub fn interaction_open(
    engine_id: u64,
    model_path: String,
    system_prompt: Option<String>,
    max_output_tokens: u32,
) -> Result<u64, String> {
    engine::api::interaction::interaction_open(
        engine_id,
        model_path,
        system_prompt,
        max_output_tokens,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn interaction_create_with_knowledge(
    runtimes: Vec<String>,
    library_path: Option<String>,
    context_tokens: u32,
    embedding_model: String,
    store_path: String,
    top_k: u32,
    threshold: f32,
    public_only: bool,
    execution_json: Option<String>,
    create_store: bool,
    runtime_json: Option<String>,
) -> Result<u64, String> {
    engine::api::interaction::interaction_create_with_knowledge(
        runtimes,
        library_path,
        context_tokens,
        embedding_model,
        store_path,
        top_k,
        threshold,
        public_only,
        execution_json,
        create_store,
        runtime_json,
    )
}

pub fn interaction_knowledge_index(engine_id: u64, record_json: String) -> Result<(), String> {
    engine::api::interaction::interaction_knowledge_index(engine_id, record_json)
}

pub fn interaction_knowledge_search(engine_id: u64, query: String) -> Result<String, String> {
    engine::api::interaction::interaction_knowledge_search(engine_id, query)
}

pub fn interaction_sources(session_id: u64) -> Result<String, String> {
    engine::api::interaction::interaction_sources(session_id)
}

pub fn interaction_history(session_id: u64) -> Result<String, String> {
    engine::api::interaction::interaction_history(session_id)
}

pub fn interaction_reconfigure(
    session_id: u64,
    max_output_tokens: u32,
    sampling_json: Option<String>,
) -> Result<(), String> {
    engine::api::interaction::interaction_reconfigure(session_id, max_output_tokens, sampling_json)
}

pub fn interaction_set_thinking(session_id: u64, enabled: bool) -> Result<(), String> {
    engine::api::interaction::interaction_set_thinking(session_id, enabled)
}

pub fn interaction_restore(
    session_id: u64,
    history: String,
    thinking: Option<bool>,
) -> Result<(), String> {
    engine::api::interaction::interaction_restore(session_id, history, thinking)
}

pub fn interaction_open_media(
    engine_id: u64,
    model_path: String,
    system_prompt: Option<String>,
    max_output_tokens: u32,
    images: bool,
    audio: bool,
) -> Result<u64, String> {
    engine::api::interaction::interaction_open_media(
        engine_id,
        model_path,
        system_prompt,
        max_output_tokens,
        images,
        audio,
    )
}

#[flutter_rust_bridge::frb(sync)]
pub fn interaction_prepare(session_id: u64) -> Result<(), String> {
    engine::api::interaction::interaction_prepare(session_id)
}

#[flutter_rust_bridge::frb(sync)]
pub fn interaction_cancel(session_id: u64) -> Result<(), String> {
    engine::api::interaction::interaction_cancel(session_id)
}

pub fn interaction_close_session(session_id: u64) -> Result<(), String> {
    engine::api::interaction::interaction_close_session(session_id)
}

pub fn interaction_close_engine(engine_id: u64) -> Result<(), String> {
    engine::api::interaction::interaction_close_engine(engine_id)
}
