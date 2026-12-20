// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Bind conversation handles to async requests and stream leases.

use super::*;

pub(crate) async fn start(
    id: u64,
    system_prompt: Option<String>,
    max_output_tokens: u32,
    sampling: Option<omnix_core::SamplingOptions>,
    thinking: bool,
) -> Result<u64, String> {
    let model = models()
        .lock()
        .map_err(|_| "Core registry unavailable")?
        .get(&id)
        .cloned()
        .ok_or("Model is closed")?;
    tokio::task::spawn_blocking(move || {
        let guard = model.lock().map_err(|_| "Model unavailable")?;
        let chat = guard
            .as_ref()
            .ok_or("Model is closed")?
            .start_conversation(omnix_core::ConversationOptions {
                thinking,
                system_prompt,
                max_output_tokens,
                sampling,
            })
            .map_err(|error| error.to_string())?;
        let id = next_id()?;
        chats()
            .lock()
            .map_err(|_| "Core registry unavailable")?
            .insert(
                id,
                Arc::new(ChatState {
                    slot: Mutex::new(Some(chat)),
                    cancel: Arc::new(AtomicBool::new(false)),
                    streaming: Mutex::new(false),
                }),
            );
        Ok(id)
    })
    .await
    .map_err(|_| "Core worker failed")?
}

pub(crate) async fn send(id: u64, text: String) -> Result<String, String> {
    send_message(id, omnix_core::CoreMessage::text(text)).await
}

pub(crate) async fn send_message(
    id: u64,
    message: omnix_core::CoreMessage,
) -> Result<String, String> {
    let chat = chats()
        .lock()
        .map_err(|_| "Core registry unavailable")?
        .get(&id)
        .cloned()
        .ok_or("Conversation is closed")?;
    tokio::task::spawn_blocking(move || {
        let mut guard = chat.slot.lock().map_err(|_| "Conversation unavailable")?;
        guard
            .as_mut()
            .ok_or("Conversation is closed")?
            .send_message(&message)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|_| "Core worker failed")?
}

pub(crate) async fn history(
    id: u64,
    snapshot: Option<String>,
    thinking: Option<bool>,
) -> Result<String, String> {
    if snapshot.is_none() && thinking.is_some() {
        return Err("Thinking transition requires a checkpoint".into());
    }
    let chat = chats()
        .lock()
        .map_err(|_| "Core registry unavailable")?
        .get(&id)
        .cloned()
        .ok_or("Conversation is closed")?;
    tokio::task::spawn_blocking(move || {
        let mut guard = chat.slot.lock().map_err(|_| "Conversation unavailable")?;
        let conversation = guard.as_mut().ok_or("Conversation is closed")?;
        if let Some(snapshot) = snapshot {
            if snapshot.len() > 20 * 1024 * 1024 {
                return Err("History snapshot too large".into());
            }
            let value: serde_json::Value =
                serde_json::from_str(&snapshot).map_err(|_| "Invalid history JSON")?;
            match value["version"].as_u64() {
                Some(3) => {
                    if thinking.is_some() {
                        return Err(
                            "Portable history uses the fresh session's configured thinking setting"
                                .into(),
                        );
                    }
                    conversation
                        .import_portable_history(
                            omnix_core::history::parse_document(&snapshot)
                                .map_err(|e| e.to_string())?,
                        )
                        .map_err(|e| e.to_string())?;
                }
                Some(1) => {
                    if snapshot.len() > 2_097_152 {
                        return Err("History snapshot too large".into());
                    }
                    let messages: Vec<(String, String)> =
                        serde_json::from_value(value["messages"].clone())
                            .map_err(|_| "Invalid history messages")?;
                    match thinking {
                        Some(enabled) => {
                            conversation.restore_history_with_thinking(messages, enabled)
                        }
                        None => conversation.restore_history(messages),
                    }
                    .map_err(|e| e.to_string())?;
                }
                Some(2) => {
                    let context = value["context"].as_str().ok_or("Invalid native context")?;
                    match thinking {
                        Some(enabled) => {
                            conversation.restore_checkpoint_with_thinking(context, enabled)
                        }
                        None => conversation.restore_checkpoint(context),
                    }
                    .map_err(|e| e.to_string())?;
                }
                _ => return Err("Unsupported history version".into()),
            }
        }
        let value = match conversation.history() {
            Ok(messages) => {
                omnix_core::validate_history(&messages).map_err(|e| e.to_string())?;
                serde_json::json!({"version":1,"messages":messages})
            }
            Err(omnix_core::CoreError::BackendFailure(reason))
                if reason == "media-history-export-unsupported" =>
            {
                let context = conversation
                    .export_checkpoint()
                    .map_err(|e| e.to_string())?;
                serde_json::json!({"version":2,"context":context})
            }
            Err(error) => return Err(error.to_string()),
        };
        serde_json::to_string(&value).map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "Core worker failed")?
}
pub(crate) async fn reconfigure(
    id: u64,
    tokens: u32,
    sampling: Option<omnix_core::SamplingOptions>,
) -> Result<(), String> {
    let chat = chats()
        .lock()
        .map_err(|_| "Core registry unavailable")?
        .get(&id)
        .cloned()
        .ok_or("Conversation closed")?;
    tokio::task::spawn_blocking(move || {
        let mut guard = chat.slot.try_lock().map_err(|_| "Conversation busy")?;
        guard
            .as_mut()
            .ok_or("Conversation closed")?
            .reconfigure(tokens, sampling)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "Core worker failed")?
}

pub(crate) async fn set_thinking(id: u64, enabled: bool) -> Result<(), String> {
    let chat = chats()
        .lock()
        .map_err(|_| "Core registry unavailable")?
        .get(&id)
        .cloned()
        .ok_or("Conversation closed")?;
    tokio::task::spawn_blocking(move || {
        let mut guard = chat.slot.try_lock().map_err(|_| "Conversation busy")?;
        guard
            .as_mut()
            .ok_or("Conversation closed")?
            .set_thinking(enabled)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "Core worker failed")?
}

pub(crate) async fn stream(
    id: u64,
    text: String,
    sink: crate::frb_generated::StreamSink<String>,
) -> Result<(), String> {
    stream_message(id, omnix_core::CoreMessage::text(text), sink).await
}

pub(crate) async fn stream_message(
    id: u64,
    message: omnix_core::CoreMessage,
    sink: crate::frb_generated::StreamSink<String>,
) -> Result<(), String> {
    stream_output(id, message, sink, false).await
}

pub(crate) async fn stream_output(
    id: u64,
    message: omnix_core::CoreMessage,
    sink: crate::frb_generated::StreamSink<String>,
    structured: bool,
) -> Result<(), String> {
    let chat = chats()
        .lock()
        .map_err(|_| "Core registry unavailable")?
        .get(&id)
        .cloned()
        .ok_or("Conversation is closed")?;
    {
        let mut active = chat
            .streaming
            .lock()
            .map_err(|_| "Conversation unavailable")?;
        if *active {
            return Err("A streaming turn is already active".into());
        }
        chat.cancel.store(false, Ordering::Release);
        *active = true;
    }
    let lease = StreamLease(chat.clone());
    tokio::task::spawn_blocking(move || {
        let _lease = lease;
        let mut guard = chat.slot.lock().map_err(|_| "Conversation unavailable")?;
        let updates = sink.clone();
        let outcome = guard
            .as_mut()
            .ok_or("Conversation is closed")?
            .send_message_events(
                &message,
                Box::new(move |delta| {
                    let (kind, text) = match delta {
                        omnix_core::ConversationDelta::Text(text) => ("text", text),
                        omnix_core::ConversationDelta::Reasoning(text) => ("reasoning", text),
                        omnix_core::ConversationDelta::Progress(phase) => {
                            ("progress", phase.as_str().to_owned())
                        }
                    };
                    if structured {
                        updates
                            .add(serde_json::json!({"kind":kind,"text":text}).to_string())
                            .is_ok()
                    } else if kind == "text" {
                        updates.add(text).is_ok()
                    } else {
                        true
                    }
                }),
                chat.cancel.clone(),
            )
            .map_err(|error| error.to_string())?;
        if structured {
            let kind = if outcome == omnix_core::StreamOutcome::Completed {
                "completed"
            } else {
                "cancelled"
            };
            sink.add(serde_json::json!({"kind":kind}).to_string())
                .map_err(|_| "Stream closed")?;
        }
        Ok(())
    })
    .await
    .map_err(|_| "Core worker failed")?
}

pub(crate) fn cancel(id: u64) -> Result<(), String> {
    if let Some(chat) = chats()
        .lock()
        .map_err(|_| "Core registry unavailable")?
        .get(&id)
    {
        if *chat
            .streaming
            .lock()
            .map_err(|_| "Conversation unavailable")?
        {
            chat.cancel.store(true, Ordering::Release);
        }
    }
    Ok(())
}
