// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Versioned conversation interchange shared by language bindings.
//! The host owns storage and supplies the system prompt for the fresh session.
use super::{validate_history, Conversation, CoreError};
use serde_json::{json, Value};

const MAX_TEXT: usize = 2 * 1024 * 1024;
const MAX_DOCUMENT: usize = 20 * 1024 * 1024;

/// Export text pairs (v1), falling back to a provider checkpoint (v2) for media.
/// Reject oversized encodings so every returned snapshot fits the import limits.
pub fn export(chat: &mut dyn Conversation) -> Result<String, CoreError> {
    let (value, limit) = match chat.history() {
        Ok(messages) => {
            validate_history(&messages)?;
            (json!({"version":1,"messages":messages}), MAX_TEXT)
        }
        Err(CoreError::BackendFailure(reason)) if reason == "media-history-export-unsupported" => (
            json!({"version":2,"context":chat.export_checkpoint()?}),
            MAX_DOCUMENT,
        ),
        Err(error) => return Err(error),
    };
    let encoded = value.to_string();
    if encoded.len() > limit {
        return Err(CoreError::InvalidRequest);
    }
    Ok(encoded)
}

/// Restore into a fresh session. Portable transcripts (v3) retain its thinking policy.
pub fn restore(
    chat: &mut dyn Conversation,
    encoded: &str,
    thinking: Option<bool>,
) -> Result<(), CoreError> {
    if encoded.len() > MAX_DOCUMENT {
        return Err(CoreError::InvalidRequest);
    }
    let mut value: Value = serde_json::from_str(encoded).map_err(|_| CoreError::InvalidRequest)?;
    match value["version"].as_u64() {
        Some(1) if encoded.len() <= MAX_TEXT => {
            let messages: Vec<(String, String)> = serde_json::from_value(value["messages"].take())
                .map_err(|_| CoreError::InvalidRequest)?;
            validate_history(&messages)?;
            match thinking {
                Some(enabled) => chat.restore_history_with_thinking(messages, enabled),
                None => chat.restore_history(messages),
            }
        }
        Some(2) => {
            let context = value["context"].as_str().ok_or(CoreError::InvalidRequest)?;
            match thinking {
                Some(enabled) => chat.restore_checkpoint_with_thinking(context, enabled),
                None => chat.restore_checkpoint(context),
            }
        }
        Some(3) if thinking.is_none() => {
            drop(value);
            chat.import_portable_history(crate::history::parse_document(encoded)?)
        }
        _ => Err(CoreError::InvalidRequest),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Session {
        pairs: Vec<(String, String)>,
        context: Option<String>,
    }

    impl Conversation for Session {
        fn send(&mut self, _: &str) -> Result<String, CoreError> {
            unreachable!()
        }
        fn history(&mut self) -> Result<Vec<(String, String)>, CoreError> {
            if self.context.is_some() {
                return Err(CoreError::BackendFailure(
                    "media-history-export-unsupported".into(),
                ));
            }
            Ok(self.pairs.clone())
        }
        fn restore_history(&mut self, pairs: Vec<(String, String)>) -> Result<(), CoreError> {
            self.pairs = pairs;
            Ok(())
        }
        fn export_checkpoint(&mut self) -> Result<String, CoreError> {
            Ok(self.context.clone().unwrap())
        }
        fn restore_checkpoint(&mut self, context: &str) -> Result<(), CoreError> {
            self.context = Some(context.to_owned());
            Ok(())
        }
    }

    #[test]
    fn portable_turn_becomes_valid_text_snapshot() {
        let mut chat = Session::default();
        let doc = r#"{"version":3,"turns":[{"input":[{"type":"text","text":"bonjour"}],"answer":"salut"}]}"#;
        assert!(restore(&mut chat, doc, Some(false)).is_err());
        restore(&mut chat, doc, None).unwrap();
        let saved = export(&mut chat).unwrap();
        let mut fresh = Session::default();
        restore(&mut fresh, &saved, None).unwrap();
        assert_eq!(
            fresh.pairs,
            [
                ("user".into(), "bonjour".into()),
                ("assistant".into(), "salut".into())
            ]
        );
    }

    #[test]
    fn media_checkpoint_preserves_native_context() {
        let mut chat = Session {
            context: Some("native payload".into()),
            ..Default::default()
        };
        let saved = export(&mut chat).unwrap();
        let mut fresh = Session::default();
        restore(&mut fresh, &saved, None).unwrap();
        assert_eq!(fresh.context, chat.context);
    }

    #[test]
    fn invalid_input_never_reaches_provider() {
        let mut chat = Session::default();
        for doc in [
            "null",
            "invalid",
            r#"{"version":99}"#,
            r#"{"version":2,"context":[]}"#,
            r#"{"version":1,"messages":[["system","x"],["assistant","y"]]}"#,
            r#"{"version":1,"messages":[["user","incomplete"]]}"#,
        ] {
            assert!(restore(&mut chat, doc, None).is_err());
        }
        assert!(chat.pairs.is_empty());
        assert!(chat.context.is_none());
    }
}
