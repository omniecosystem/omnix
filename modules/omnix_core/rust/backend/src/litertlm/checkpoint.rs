// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Validate and restore native conversation snapshots.

use super::*;

fn checkpoint_catalog(tools: &[ToolDefinition]) -> serde_json::Value {
    serde_json::json!(tools
        .iter()
        .map(|t| serde_json::json!({
            "name": t.name, "description": t.description, "parameters": t.parameters
        }))
        .collect::<Vec<_>>())
}

#[cfg(test)]
pub(super) fn tool_checkpoint(
    history: &[serde_json::Value],
    tools: &[ToolDefinition],
    options: &ConversationOptions,
) -> String {
    tool_checkpoint_enabled(history, tools, options, true)
}

pub(super) fn tool_checkpoint_enabled(
    history: &[serde_json::Value],
    tools: &[ToolDefinition],
    options: &ConversationOptions,
    enabled: bool,
) -> String {
    serde_json::json!({
        "version": 1, "runtime": "litertlm", "tools": checkpoint_catalog(tools),
        "toolsEnabled": enabled,
        "systemPrompt": options.system_prompt, "maxOutputTokens": options.max_output_tokens,
        "sampling": options.sampling,
        "thinking": options.thinking,
        "messages": history.iter().map(|m| {
            let mut message = serde_json::json!({
                "role": m["role"], "content": m["content"], "tool_calls": m["tool_calls"]
            });
            if let Some(reasoning) = m.get("reasoning_content") {
                message["reasoning_content"] = reasoning.clone();
            }
            message
        }).collect::<Vec<_>>()
    })
    .to_string()
}

pub(super) fn checkpoint_tools_enabled(snapshot: &str) -> Result<bool, CoreError> {
    let value: serde_json::Value =
        serde_json::from_str(snapshot).map_err(|_| CoreError::InvalidRequest)?;
    match value.get("toolsEnabled") {
        None => Ok(true), // Existing checkpoints predate availability switching.
        Some(value) => value.as_bool().ok_or(CoreError::InvalidRequest),
    }
}

fn checkpoint_thinking(value: &serde_json::Value) -> Result<bool, CoreError> {
    match value.get("thinking") {
        None => Ok(false), // Old checkpoints were generated with thinking disabled.
        Some(value) => value.as_bool().ok_or(CoreError::InvalidRequest),
    }
}

// Validate the saved configuration before explicitly changing only the future
// reasoning setting. Model/system/sampler/tool catalog checks remain binding.
pub(super) fn thinking_checkpoint_history(
    snapshot: &str,
    tools: &[ToolDefinition],
    options: &ConversationOptions,
) -> Result<Vec<serde_json::Value>, CoreError> {
    if snapshot.len() > 16 * 1024 * 1024 {
        return Err(failure("tool-history-size-limit"));
    }
    let value: serde_json::Value =
        serde_json::from_str(snapshot).map_err(|_| CoreError::InvalidRequest)?;
    let mut saved = options.clone();
    saved.thinking = checkpoint_thinking(&value)?;
    tool_checkpoint_history(snapshot, tools, &saved)
}

pub(super) fn ordinary_checkpoint_history(
    snapshot: &str,
) -> Result<Vec<serde_json::Value>, CoreError> {
    if snapshot.len() > 16 * 1024 * 1024 {
        return Err(failure("tool-history-size-limit"));
    }
    let value: serde_json::Value =
        serde_json::from_str(snapshot).map_err(|_| CoreError::InvalidRequest)?;
    if value["tools"] != serde_json::json!([]) {
        return Err(failure("chat-import-requires-ordinary-context"));
    }
    let options = ConversationOptions {
        thinking: checkpoint_thinking(&value)?,
        system_prompt: serde_json::from_value(value["systemPrompt"].clone())
            .map_err(|_| CoreError::InvalidRequest)?,
        max_output_tokens: serde_json::from_value(value["maxOutputTokens"].clone())
            .map_err(|_| CoreError::InvalidRequest)?,
        sampling: serde_json::from_value(value["sampling"].clone())
            .map_err(|_| CoreError::InvalidRequest)?,
    };
    tool_checkpoint_history(snapshot, &[], &options)
}

/// Accepts completed native exchanges with bounded, validated owned media.
/// A checkpoint is context,
/// never authority: current declarations/settings must match; grants are absent.
pub(super) fn tool_checkpoint_history(
    snapshot: &str,
    tools: &[ToolDefinition],
    options: &ConversationOptions,
) -> Result<Vec<serde_json::Value>, CoreError> {
    if snapshot.len() > 16 * 1024 * 1024 {
        return Err(failure("tool-history-size-limit"));
    }
    let value: serde_json::Value =
        serde_json::from_str(snapshot).map_err(|_| CoreError::InvalidRequest)?;
    checkpoint_tools_enabled(snapshot)?;
    let thinking = checkpoint_thinking(&value)?;
    if value["version"] != 1
        || value["runtime"] != "litertlm"
        || value["tools"] != checkpoint_catalog(tools)
        || value["systemPrompt"] != serde_json::json!(options.system_prompt)
        || value["maxOutputTokens"] != options.max_output_tokens
        || value["sampling"] != serde_json::json!(options.sampling)
        || thinking != options.thinking
    {
        return Err(failure("tool-history-configuration-mismatch"));
    }
    let messages = value["messages"]
        .as_array()
        .ok_or(CoreError::InvalidRequest)?;
    if messages.len() > 10000 {
        return Err(failure("conversation-history-limit"));
    }
    let mut expected = "user";
    let mut pending = vec![];
    for (index, message) in messages.iter().enumerate() {
        if message["role"] != expected {
            return Err(failure("tool-history-unbalanced"));
        }
        if expected != "assistant"
            && (!message["tool_calls"].is_null() || message.get("reasoning_content").is_some())
        {
            return Err(CoreError::InvalidRequest);
        }
        match expected {
            "assistant" => {
                let turn =
                    parse_tool_turn_with_completion(message, tools, index, !pending.is_empty())?;
                pending = turn.calls;
                expected = if pending.is_empty() { "user" } else { "tool" };
            }
            "user" => {
                let parts = message["content"]
                    .as_array()
                    .ok_or(CoreError::InvalidRequest)?;
                if parts.is_empty() || parts.len() > 16 {
                    return Err(CoreError::InvalidRequest);
                }
                let mut decoded = Vec::with_capacity(parts.len());
                for part in parts {
                    if part.as_object().is_none_or(|p| p.len() != 2) {
                        return Err(CoreError::InvalidRequest);
                    }
                    decoded.push(match part["type"].as_str() {
                        Some("text") => MessagePart::Text(
                            part["text"]
                                .as_str()
                                .ok_or(CoreError::InvalidRequest)?
                                .to_owned(),
                        ),
                        Some(kind @ ("image" | "audio")) => {
                            let blob = part["blob"].as_str().ok_or(CoreError::InvalidRequest)?;
                            let bytes = base64::engine::general_purpose::STANDARD
                                .decode(blob)
                                .map_err(|_| CoreError::InvalidRequest)?;
                            if kind == "image" {
                                MessagePart::Image(bytes)
                            } else {
                                MessagePart::Audio(bytes)
                            }
                        }
                        _ => return Err(CoreError::InvalidRequest),
                    });
                }
                CoreMessage { parts: decoded }.validate(
                    &[
                        InputModality::Text,
                        InputModality::Image,
                        InputModality::Audio,
                    ]
                    .into(),
                )?;
                expected = "assistant";
            }
            "tool" => {
                let parts = message["content"]
                    .as_array()
                    .ok_or(CoreError::InvalidRequest)?;
                if parts.len() != pending.len()
                    || parts.iter().zip(&pending).any(|(p, c)| {
                        p["type"] != "tool_response"
                            || p["name"] != c.name
                            || p.get("response").is_none()
                            || p["response"].to_string().len() > 65536
                    })
                {
                    return Err(failure("tool-history-unbalanced"));
                }
                expected = "assistant";
            }
            _ => unreachable!(),
        }
    }
    if expected != "user" {
        return Err(failure("tool-history-unbalanced"));
    }
    Ok(messages.clone())
}
