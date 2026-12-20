// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn native_constraints_are_enabled_only_for_tool_conversations() {
    assert!(!constrained_tool_decoding(&[]));
    assert!(constrained_tool_decoding(&[tool()]));
}

#[test]
fn tool_stream_accumulates_text_and_complete_calls_without_exposing_arguments() {
    let mut stream = ToolStreamAccumulator::default();
    assert_eq!(
        stream
            .push(r#"{"role":"assistant","content":[{"type":"text","text":"Checking "}]}"#)
            .unwrap(),
        "Checking "
    );
    assert_eq!(stream.push(r#"{"role":"assistant","tool_calls":[{"type":"function","function":{"name":"search_knowledge","arguments":{"query":"reset"}}}]}"#).unwrap(), "");
    let turn = parse_tool_turn(&stream.message(), &[tool()], 0).unwrap();
    assert_eq!(turn.text, "Checking ");
    assert_eq!(turn.calls.len(), 1);
    assert!(stream
        .push(r#"{"role":"assistant","content":[{"type":"audio","data":"x"}]}"#)
        .is_err());
    assert!(stream.push(r#"{"role":"tool"}"#).is_err());
}
pub(super) fn tool() -> ToolDefinition {
    ToolDefinition {
        name: "search_knowledge".into(),
        description: "Search".into(),
        parameters: serde_json::json!({"type":"object"}),
    }
}
#[test]
fn typed_tools_preserve_arguments_and_balance_native_result_messages() {
    let raw = serde_json::json!({"role":"assistant", "tool_calls":[{"type":"function","function":{"name":"search_knowledge","arguments":{"query":"reset"}}}]});
    let turn = parse_tool_turn(&raw, &[tool()], 2).unwrap();
    assert_eq!(turn.calls[0].id, "2:0");
    assert_eq!(turn.calls[0].arguments["query"], "reset");
    assert!(encode_tool_input(
        &ToolInput::User(CoreMessage::text("interrupt")),
        &turn.calls
    )
    .is_err());
    assert!(encode_tool_input(&ToolInput::Results(vec![]), &turn.calls).is_err());
    let input = encode_tool_input(
        &ToolInput::Results(vec![ToolResult {
            call_id: "2:0".into(),
            value: serde_json::json!({"answer":"blue"}),
        }]),
        &turn.calls,
    )
    .unwrap();
    assert_eq!(input["role"], "tool");
    assert_eq!(input["content"][0]["type"], "tool_response");
    assert_eq!(input["content"][0]["name"], "search_knowledge");
}
#[test]
fn refuses_undeclared_calls_and_nonobject_arguments() {
    for function in [
        serde_json::json!({"name":"control_device","arguments":{}}),
        serde_json::json!({"name":"search_knowledge","arguments":"{}"}),
    ] {
        let raw = serde_json::json!({"role":"assistant","tool_calls":[{"type":"function","function":function}]});
        assert!(parse_tool_turn(&raw, &[tool()], 0).is_err());
    }
    assert!(parse_tool_turn(&serde_json::json!({"role":"assistant"}), &[tool()], 0).is_err());
}
#[test]
fn empty_completion_is_allowed_only_after_balanced_tool_results() {
    let raw = serde_json::json!({"role":"assistant","content":[]});
    assert!(parse_tool_turn_with_completion(&raw, &[tool()], 0, false).is_err());
    let completed = parse_tool_turn_with_completion(&raw, &[tool()], 1, true).unwrap();
    assert!(completed.text.is_empty());
    assert!(completed.calls.is_empty());
    assert!(parse_tool_turn_with_completion(
        &serde_json::json!({"role":"tool","content":[]}),
        &[tool()],
        1,
        true
    )
    .is_err());
    assert!(encode_tool_input(&ToolInput::Results(vec![]), &[]).is_err());
}
#[test]
fn system_message_encodes_content_not_a_nested_chat_message() {
    let content = system_message("Reply with JSON only.\n\"quoted\"\0");
    let decoded: serde_json::Value = serde_json::from_slice(content.as_bytes()).unwrap();
    assert_eq!(
        decoded.as_str(),
        Some("Reply with JSON only.\n\"quoted\"\0")
    );
}
