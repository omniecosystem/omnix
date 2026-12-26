//! Binding-owned handles; no Flutter types enter the inference implementation.

#[derive(Debug, Clone, Copy)]
pub enum CoreInputKind {
    Text,
    Image,
    Audio,
}

#[derive(Debug, Clone)]
pub struct CoreInputPart {
    pub kind: CoreInputKind,
    pub text: Option<String>,
    pub bytes: Vec<u8>,
}

fn input_message(parts: Vec<CoreInputPart>) -> Result<omnix_core::CoreMessage, String> {
    use omnix_core::{CoreMessage, InputModality, MessagePart};
    let parts = parts
        .into_iter()
        .map(|part| match part.kind {
            CoreInputKind::Text if part.bytes.is_empty() => part
                .text
                .map(MessagePart::Text)
                .ok_or("Text input is missing"),
            CoreInputKind::Image if part.text.is_none() => Ok(MessagePart::Image(part.bytes)),
            CoreInputKind::Audio if part.text.is_none() => Ok(MessagePart::Audio(part.bytes)),
            _ => Err("Invalid input part"),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let message = CoreMessage { parts };
    message
        .validate(
            &[
                InputModality::Text,
                InputModality::Image,
                InputModality::Audio,
            ]
            .into(),
        )
        .map_err(|e| e.to_string())?;
    Ok(message)
}

#[cfg(test)]
mod message_tests {
    use super::*;
    #[test]
    fn validates_parts_before_accessing_native_handles() {
        assert!(input_message(vec![]).is_err());
        assert!(input_message(vec![CoreInputPart {
            kind: CoreInputKind::Text,
            text: Some("hello".into()),
            bytes: vec![1]
        }])
        .is_err());
        assert!(input_message(vec![CoreInputPart {
            kind: CoreInputKind::Image,
            text: None,
            bytes: vec![1, 2, 3]
        }])
        .is_err());
        assert!(input_message(vec![CoreInputPart {
            kind: CoreInputKind::Text,
            text: Some("hello".into()),
            bytes: vec![]
        }])
        .is_ok());
    }
}

#[cfg(all(test, not(target_arch = "wasm32"), not(feature = "litertlm")))]
mod selection_tests {
    #[test]
    fn disabled_litertlm_fails_before_loading_native_code() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let error = runtime
            .block_on(super::core_load_trusted_model(
                "not-a-library".into(),
                "not-a-model".into(),
                2048,
            ))
            .unwrap_err();
        assert!(error.contains("runtime is not enabled"));
    }
}

#[flutter_rust_bridge::frb(sync)]
pub fn core_supported_platforms() -> Vec<String> {
    if cfg!(all(
        target_os = "windows",
        any(feature = "litertlm", feature = "llamacpp")
    )) {
        vec!["windows".into()]
    } else if cfg!(all(target_os = "android", feature = "litertlm")) {
        vec!["android".into()]
    } else if cfg!(all(
        target_arch = "aarch64",
        feature = "litertlm",
        any(target_os = "macos", target_os = "ios")
    )) {
        vec![std::env::consts::OS.into()]
    } else {
        vec![]
    }
}

#[cfg(not(target_arch = "wasm32"))]
use crate::native;

pub async fn core_load_trusted_model(
    library_path: String,
    model_path: String,
    context_tokens: u32,
) -> Result<u64, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::load(library_path, model_path, context_tokens).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (library_path, model_path, context_tokens);
        Err("Native Core is unavailable on web".into())
    }
}
pub async fn core_start_conversation(
    model_id: u64,
    system_prompt: Option<String>,
    max_output_tokens: u32,
) -> Result<u64, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::start(model_id, system_prompt, max_output_tokens, None, false).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (model_id, system_prompt, max_output_tokens);
        Err("Native Core is unavailable on web".into())
    }
}

pub async fn core_start_sampled_conversation(
    model_id: u64,
    system_prompt: Option<String>,
    max_output_tokens: u32,
    sampling_json: Option<String>,
    thinking: bool,
) -> Result<u64, String> {
    let sampling: Option<omnix_core::SamplingOptions> = sampling_json
        .as_deref()
        .map(|json| serde_json::from_str(json).map_err(|_| "Invalid sampling configuration"))
        .transpose()?;
    if let Some(sampling) = &sampling {
        sampling.validate().map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::start(
            model_id,
            system_prompt,
            max_output_tokens,
            sampling,
            thinking,
        )
        .await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (
            model_id,
            system_prompt,
            max_output_tokens,
            sampling,
            thinking,
        );
        Err("Native Core is unavailable on web".into())
    }
}

/// Routes a host-approved local container to its compiled/trusted runtime.
pub async fn core_load_configured_model(
    model_path: String,
    library_path: Option<String>,
    context_tokens: u32,
    images: bool,
    audio: bool,
    cache_directory: String,
) -> Result<u64, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::load_routed_configured(
            model_path,
            library_path,
            context_tokens,
            images,
            audio,
            Some(cache_directory),
        )
        .await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (
            model_path,
            library_path,
            context_tokens,
            images,
            audio,
            cache_directory,
        );
        Err("Native Core is unavailable on web".into())
    }
}

/// Acquires an independent handle to a compatible shared native engine.
pub async fn core_load_shared_model(
    model_path: String,
    library_path: Option<String>,
    context_tokens: u32,
    images: bool,
    audio: bool,
    cache_directory: Option<String>,
) -> Result<u64, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::load_routed_owned(
            model_path,
            library_path,
            context_tokens,
            images,
            audio,
            cache_directory,
            true,
        )
        .await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (
            model_path,
            library_path,
            context_tokens,
            images,
            audio,
            cache_directory,
        );
        Err("Native Core is unavailable on web".into())
    }
}

/// Reports shared engines retained by this binding's owners and conversations.
#[flutter_rust_bridge::frb(sync)]
pub fn core_shared_model_count() -> Result<u32, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::shared_count()
    }
    #[cfg(target_arch = "wasm32")]
    {
        Ok(0)
    }
}

/// Routes a host-approved local container to its compiled/trusted runtime.
pub async fn core_load_routed_model(
    model_path: String,
    library_path: Option<String>,
    context_tokens: u32,
) -> Result<u64, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::load_routed(model_path, library_path, context_tokens).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (model_path, library_path, context_tokens);
        Err("Native Core is unavailable on web".into())
    }
}
pub async fn core_send(conversation_id: u64, text: String) -> Result<String, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::send(conversation_id, text).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (conversation_id, text);
        Err("Native Core is unavailable on web".into())
    }
}

pub async fn core_load_media_model(
    model_path: String,
    library_path: Option<String>,
    context_tokens: u32,
    images: bool,
    audio: bool,
) -> Result<u64, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::load_routed_with_media(model_path, library_path, context_tokens, images, audio)
            .await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (model_path, library_path, context_tokens, images, audio);
        Err("Native Core is unavailable on web".into())
    }
}

pub async fn core_send_message(
    conversation_id: u64,
    parts: Vec<CoreInputPart>,
) -> Result<String, String> {
    let message = input_message(parts)?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::send_message(conversation_id, message).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (conversation_id, message);
        Err("Native Core is unavailable on web".into())
    }
}

pub async fn core_send_message_stream(
    conversation_id: u64,
    parts: Vec<CoreInputPart>,
    sink: crate::frb_generated::StreamSink<String>,
) -> Result<(), String> {
    let message = input_message(parts)?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::stream_message(conversation_id, message, sink).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (conversation_id, message, sink);
        Err("Native Core is unavailable on web".into())
    }
}

/// Streams distinct runtime output channels with explicit terminal events.
pub async fn core_send_message_events(
    conversation_id: u64,
    parts: Vec<CoreInputPart>,
    sink: crate::frb_generated::StreamSink<String>,
) -> Result<(), String> {
    let result = async {
        let message = input_message(parts)?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            native::stream_output(conversation_id, message, sink.clone(), true).await
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (conversation_id, message);
            Err::<(), String>("Native Core is unavailable on web".into())
        }
    }
    .await;
    if let Err(error) = result {
        let _ = sink.add(serde_json::json!({"kind":"failed", "text":error}).to_string());
    }
    Ok(())
}

/// Exports native text history, or restores a versioned snapshot into a fresh conversation.
pub async fn core_conversation_history(
    conversation_id: u64,
    snapshot: Option<String>,
    thinking: Option<bool>,
) -> Result<String, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::history(conversation_id, snapshot, thinking).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (conversation_id, snapshot, thinking);
        Err("Native Core is unavailable on web".into())
    }
}
pub async fn core_reconfigure_conversation(
    conversation_id: u64,
    max_output_tokens: u32,
    sampling_json: Option<String>,
) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let sampling = sampling_json
            .map(|json| serde_json::from_str::<omnix_core::SamplingOptions>(&json))
            .transpose()
            .map_err(|_| "Invalid sampling configuration")?;
        native::reconfigure(conversation_id, max_output_tokens, sampling).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (conversation_id, max_output_tokens, sampling_json);
        Err("Native Core is unavailable on web".into())
    }
}

pub async fn core_set_thinking(conversation_id: u64, enabled: bool) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::set_thinking(conversation_id, enabled).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (conversation_id, enabled);
        Err("Native Core is unavailable on web".into())
    }
}

pub async fn core_send_stream(
    conversation_id: u64,
    text: String,
    sink: crate::frb_generated::StreamSink<String>,
) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::stream(conversation_id, text, sink).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (conversation_id, text, sink);
        Err("Native Core is unavailable on web".into())
    }
}

pub fn core_cancel_generation(conversation_id: u64) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::cancel(conversation_id)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = conversation_id;
        Ok(())
    }
}
pub async fn core_close_model(model_id: u64) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::close_model(model_id).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = model_id;
        Ok(())
    }
}
pub async fn core_close_conversation(conversation_id: u64) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::close_chat(conversation_id).await
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = conversation_id;
        Ok(())
    }
}
