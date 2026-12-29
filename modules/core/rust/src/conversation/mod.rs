// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Conversation, sampling and streaming contracts shared by providers.

use super::*;

#[cfg(feature = "history")]
pub mod snapshot;

/// Settings for a text conversation. Limits are enforced by the backend.
#[derive(Debug, Clone)]
pub struct ConversationOptions {
    /// Explicit native reasoning configuration. Unsupported runtimes reject it.
    pub thinking: bool,
    pub system_prompt: Option<String>,
    pub max_output_tokens: u32,
    pub sampling: Option<SamplingOptions>,
}

/// Explicit sampler configuration shared by runtime adapters.
/// `None` on a conversation preserves the runtime's existing default behavior.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SamplingOptions {
    pub temperature: f32,
    pub top_k: u32,
    pub top_p: f32,
    pub seed: u32,
}

impl SamplingOptions {
    pub fn validate(&self) -> Result<(), CoreError> {
        if !self.temperature.is_finite()
            || !(0.0..=2.0).contains(&self.temperature)
            || !(1..=10000).contains(&self.top_k)
            || !self.top_p.is_finite()
            || self.top_p <= 0.0
            || self.top_p > 1.0
            || self.seed > i32::MAX as u32
        {
            return Err(CoreError::InvalidRequest);
        }
        Ok(())
    }
}

/// Whether a streaming turn reached its normal end or was stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamOutcome {
    Completed,
    Cancelled,
}

/// Runtime-reported output channels; reasoning is never inferred from prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationDelta {
    Text(String),
    Reasoning(String),
    Progress(RecoveryPhase),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryPhase {
    SummarizingContext,
    RestoringContext,
    ResumingResponse,
}
impl RecoveryPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SummarizingContext => "summarizingContext",
            Self::RestoringContext => "restoringContext",
            Self::ResumingResponse => "resumingResponse",
        }
    }
}

/// A stateful text conversation with optional streaming support.
pub trait Conversation: Send {
    /// Opts into bounded context compaction. Disabled by default.
    /// Unsupported providers reject enabling rather than silently dropping history.
    fn configure_compaction(&mut self, enabled: bool) -> Result<(), CoreError> {
        if enabled {
            return Err(CoreError::BackendFailure(
                "context-compaction-unsupported".into(),
            ));
        }
        Ok(())
    }
    /// Imports host-recorded semantic context, not native state or executable calls.
    #[cfg(feature = "history")]
    fn import_portable_history(
        &mut self,
        history: Vec<history::HistoryTurn>,
    ) -> Result<(), CoreError> {
        self.restore_history(history::text_pairs(&history)?)
    }
    /// Restores validated context and explicitly selects future reasoning output.
    fn restore_checkpoint_with_thinking(
        &mut self,
        _checkpoint: &str,
        _enabled: bool,
    ) -> Result<(), CoreError> {
        Err(CoreError::BackendFailure(
            "thinking-restoration-unsupported".into(),
        ))
    }
    fn restore_history_with_thinking(
        &mut self,
        _messages: Vec<(String, String)>,
        _enabled: bool,
    ) -> Result<(), CoreError> {
        Err(CoreError::BackendFailure(
            "thinking-restoration-unsupported".into(),
        ))
    }
    /// Changes future reasoning output between completed turns without erasing context.
    fn set_thinking(&mut self, _enabled: bool) -> Result<(), CoreError> {
        Err(CoreError::BackendFailure(
            "thinking-reconfiguration-unsupported".into(),
        ))
    }
    fn configure_context(
        &mut self,
        _policy: Option<working_context::SharedContextPolicy>,
    ) -> Result<(), CoreError> {
        Err(CoreError::BackendFailure(
            "context-policy-unsupported".into(),
        ))
    }
    fn context_usage(&mut self) -> Result<Option<working_context::ContextUsage>, CoreError> {
        Ok(None)
    }
    fn reconfigure(
        &mut self,
        _max_output_tokens: u32,
        _sampling: Option<SamplingOptions>,
    ) -> Result<(), CoreError> {
        Err(CoreError::BackendFailure(
            "reconfiguration-unsupported".into(),
        ))
    }
    fn send(&mut self, text: &str) -> Result<String, CoreError>;

    fn send_message(&mut self, message: &CoreMessage) -> Result<String, CoreError> {
        self.send(&message.text_only()?)
    }

    fn send_message_stream(
        &mut self,
        message: &CoreMessage,
        consumer: Box<dyn FnMut(String) -> bool + Send>,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<StreamOutcome, CoreError> {
        self.send_stream(&message.text_only()?, consumer, cancel)
    }

    /// Streams distinct output channels. Text-only backends emit only text.
    /// Returning false requests cancellation with the same lifetime guarantees
    /// as `send_message_stream`.
    fn send_message_events(
        &mut self,
        message: &CoreMessage,
        mut consumer: Box<dyn FnMut(ConversationDelta) -> bool + Send>,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<StreamOutcome, CoreError> {
        self.send_message_stream(
            message,
            Box::new(move |text| consumer(ConversationDelta::Text(text))),
            cancel,
        )
    }

    fn history(&mut self) -> Result<Vec<(String, String)>, CoreError> {
        Err(CoreError::BackendFailure("history-unsupported".into()))
    }

    fn restore_history(&mut self, _messages: Vec<(String, String)>) -> Result<(), CoreError> {
        Err(CoreError::BackendFailure("history-unsupported".into()))
    }

    /// A bounded runtime-owned snapshot for context that text history cannot represent.
    fn export_checkpoint(&mut self) -> Result<String, CoreError> {
        Err(CoreError::BackendFailure("checkpoint-unsupported".into()))
    }
    fn restore_checkpoint(&mut self, _checkpoint: &str) -> Result<(), CoreError> {
        Err(CoreError::BackendFailure("checkpoint-unsupported".into()))
    }

    /// Runs a streaming turn. Returning false from the consumer requests stop.
    /// Native callback data must be copied before delivering owned text here.
    fn send_stream(
        &mut self,
        _text: &str,
        _consumer: Box<dyn FnMut(String) -> bool + Send>,
        _cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<StreamOutcome, CoreError> {
        Err(CoreError::BackendFailure("streaming-unsupported".into()))
    }
}

pub fn validate_history(messages: &[(String, String)]) -> Result<(), CoreError> {
    if messages.len() > 10000
        || !messages.len().is_multiple_of(2)
        || messages
            .iter()
            .try_fold(0usize, |size, (_, text)| size.checked_add(text.len()))
            .unwrap_or(usize::MAX)
            > 1_048_576
        || messages.iter().enumerate().any(|(i, (role, text))| {
            role != if i % 2 == 0 { "user" } else { "assistant" } || text.contains('\0')
        })
    {
        return Err(CoreError::InvalidRequest);
    }
    Ok(())
}

#[cfg(test)]
mod conversation_events_tests {
    use super::*;
    #[test]
    fn text_only_implementations_keep_streaming_and_consumer_cancellation() {
        struct Chat;
        impl Conversation for Chat {
            fn send(&mut self, _: &str) -> Result<String, CoreError> {
                unreachable!()
            }
            fn send_stream(
                &mut self,
                text: &str,
                mut consumer: Box<dyn FnMut(String) -> bool + Send>,
                _: std::sync::Arc<std::sync::atomic::AtomicBool>,
            ) -> Result<StreamOutcome, CoreError> {
                Ok(if consumer(text.to_owned()) {
                    StreamOutcome::Completed
                } else {
                    StreamOutcome::Cancelled
                })
            }
        }
        let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let received = events.clone();
        assert_eq!(
            Chat.send_message_events(
                &CoreMessage::text("plain"),
                Box::new(move |event| {
                    received.lock().unwrap().push(event);
                    false
                }),
                std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))
            )
            .unwrap(),
            StreamOutcome::Cancelled
        );
        assert_eq!(
            *events.lock().unwrap(),
            vec![ConversationDelta::Text("plain".into())]
        );
    }
}

#[cfg(test)]
mod tests;
