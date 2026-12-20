// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Validate tool input and decode structured runtime replies.

use super::*;

pub(super) fn constrained_tool_decoding(tools: &[ToolDefinition]) -> bool {
    !tools.is_empty()
}

pub(super) fn encode_tool_input(
    input: &ToolInput,
    pending: &[ToolCall],
) -> Result<serde_json::Value, CoreError> {
    match input {
        ToolInput::User(message) => {
            if !pending.is_empty() {
                return Err(CoreError::InvalidRequest);
            }
            message.validate(
                &[
                    InputModality::Text,
                    InputModality::Image,
                    InputModality::Audio,
                ]
                .into(),
            )?;
            Ok(encode_input(message))
        }
        ToolInput::Results(results) => {
            crate::tools::validate_results(pending, results)?;
            let content: Vec<_> = pending.iter().zip(results).map(|(call, result)| serde_json::json!({"type":"tool_response","name":call.name,"response":result.value})).collect();
            Ok(serde_json::json!({"role":"tool","content":content}))
        }
    }
}

#[cfg(test)]
pub(super) fn parse_tool_turn(
    raw: &serde_json::Value,
    tools: &[ToolDefinition],
    turn: usize,
) -> Result<ToolTurn, CoreError> {
    parse_tool_turn_with_completion(raw, tools, turn, false)
}

pub(super) fn parse_tool_turn_with_completion(
    raw: &serde_json::Value,
    tools: &[ToolDefinition],
    turn: usize,
    completing_tools: bool,
) -> Result<ToolTurn, CoreError> {
    if raw["role"] != "assistant" {
        return Err(failure("response-role"));
    }
    let content = response_content(raw, true)?;
    let text = content.text;
    let mut calls = vec![];
    if let Some(value) = raw.get("tool_calls").filter(|v| !v.is_null()) {
        let native = value
            .as_array()
            .ok_or_else(|| failure("response-tool-calls"))?;
        if native.len() > 16 {
            return Err(failure("tool-call-count-limit"));
        }
        for (index, call) in native.iter().enumerate() {
            let function = &call["function"];
            let name = function["name"]
                .as_str()
                .ok_or_else(|| failure("tool-name"))?;
            let arguments = function["arguments"].clone();
            if call["type"] != "function"
                || !arguments.is_object()
                || arguments.to_string().len() > 65536
                || !tools.iter().any(|tool| tool.name == name)
            {
                return Err(failure("tool-call-invalid"));
            }
            calls.push(ToolCall {
                id: format!("{turn}:{index}"),
                name: name.into(),
                arguments,
            });
        }
    }
    // A successfully completed native continuation can end with the tool's
    // structured result and no additional prose. Initial user turns cannot.
    if text.is_empty() && calls.is_empty() && !completing_tools {
        // Counts only: never log prompts, tool arguments or reasoning contents.
        log::warn!(
            "[Omnix][response] empty-tool-turn reasoning_bytes={} content_parts={} declared_tools={} completing_tools={}",
            content.reasoning.len(),
            raw["content"].as_array().map_or(0, Vec::len),
            tools.len(),
            completing_tools,
        );
        return Err(failure("response-empty"));
    }
    Ok(ToolTurn { text, calls })
}

pub(super) fn parse_reply(json: &str) -> Result<String, CoreError> {
    parse_reply_inner(json, false)
}

// Upstream channel_util.cc emits reasoning_content separately from content.
// Never infer a reasoning channel from prose, tags or arbitrary channel names.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct ResponseContent {
    pub(super) text: String,
    pub(super) reasoning: String,
}

pub(super) fn response_content(
    value: &serde_json::Value,
    allow_missing_content: bool,
) -> Result<ResponseContent, CoreError> {
    let reasoning = match value.get("reasoning_content") {
        None | Some(serde_json::Value::Null) => String::new(),
        Some(serde_json::Value::String(text)) => text.clone(),
        _ => return Err(failure("response-reasoning")),
    };
    let parts = match value.get("content").filter(|value| !value.is_null()) {
        None if allow_missing_content => &[][..],
        Some(serde_json::Value::Array(parts)) => parts.as_slice(),
        _ => return Err(failure("response-content")),
    };
    let mut text = String::new();
    for part in parts {
        if part["type"] != "text" {
            return Err(failure(if allow_missing_content {
                "response-part-unsupported"
            } else {
                "response-modality-unsupported"
            }));
        }
        text.push_str(
            part["text"]
                .as_str()
                .ok_or_else(|| failure("response-text"))?,
        );
    }
    if text.len().saturating_add(reasoning.len()) > 1_048_576 {
        return Err(failure("response-size-limit"));
    }
    Ok(ResponseContent { text, reasoning })
}

pub(super) fn parse_reply_inner(json: &str, allow_empty: bool) -> Result<String, CoreError> {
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
    let text = response_content(&value, false)?.text;
    if text.is_empty() && !allow_empty {
        return Err(failure("response-empty"));
    }
    Ok(text)
}
