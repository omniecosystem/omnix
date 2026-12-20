// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Tool conversation requests and streaming.

use super::*;

impl ToolChat {
    fn import_chat(&mut self, history: Vec<serde_json::Value>) -> Result<(), CoreError> {
        for message in &history {
            if let Some(parts) = message["content"].as_array() {
                for part in parts {
                    let modality = match part["type"].as_str() {
                        Some("image") => Some(InputModality::Image),
                        Some("audio") => Some(InputModality::Audio),
                        _ => None,
                    };
                    if modality.is_some_and(|m| !self.0.worker.modalities.contains(&m)) {
                        return Err(failure("input-modality-not-enabled"));
                    }
                }
            }
        }
        let (tx, rx) = mpsc::channel();
        self.0
            .worker
            .sender
            .send(Command::ImportChat(self.0.id, history, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn checkpoint(&mut self, snapshot: Option<String>) -> Result<String, CoreError> {
        let (tx, rx) = mpsc::channel();
        self.0
            .worker
            .sender
            .send(Command::ToolCheckpoint(self.0.id, snapshot, None, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn turn(&mut self, input: ToolInput) -> Result<ToolTurn, CoreError> {
        let (tx, rx) = mpsc::channel();
        self.0
            .worker
            .sender
            .send(Command::Tool(self.0.id, input, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn stream(
        &mut self,
        input: ToolInput,
        consumer: Box<dyn FnMut(ConversationDelta) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<ToolTurn, CoreError> {
        let (tx, rx) = mpsc::channel();
        self.0
            .worker
            .sender
            .send(Command::ToolStream(self.0.id, input, consumer, cancel, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
}
impl ToolConversation for ToolChat {
    fn try_rewind_interrupted_turn(
        &mut self,
        checkpoint: &str,
        message: &CoreMessage,
        partial: &str,
    ) -> Result<bool, CoreError> {
        let (tx, rx) = mpsc::channel();
        self.0
            .worker
            .sender
            .send(Command::RewindInterrupted(
                self.0.id,
                checkpoint.to_owned(),
                message.clone(),
                partial.to_owned(),
                tx,
            ))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn import_portable_history(
        &mut self,
        history: Vec<crate::history::HistoryTurn>,
    ) -> Result<(), CoreError> {
        self.import_chat(portable_native_history(
            &history,
            &self.0.worker.modalities,
        )?)
    }
    fn restore_checkpoint_with_thinking(
        &mut self,
        checkpoint: &str,
        enabled: bool,
    ) -> Result<(), CoreError> {
        self.0
            .restore_checkpoint_with_thinking(checkpoint, enabled)?;
        self.1.thinking = enabled;
        Ok(())
    }
    fn set_thinking(&mut self, enabled: bool) -> Result<(), CoreError> {
        self.0.set_thinking(enabled)?;
        self.1.thinking = enabled;
        Ok(())
    }
    fn restore_interrupted_turn(
        &mut self,
        checkpoint: &str,
        message: &CoreMessage,
        partial: &str,
    ) -> Result<(), CoreError> {
        let history = tool_checkpoint_history(checkpoint, &self.2, &self.1)?;
        let mut snapshot: serde_json::Value =
            serde_json::from_str(checkpoint).map_err(|_| CoreError::InvalidRequest)?;
        let mut messages = history;
        messages.push(encode_input(message));
        messages.push(
            serde_json::json!({"role":"assistant", "content":[{"type":"text", "text":partial}]}),
        );
        snapshot["messages"] = serde_json::Value::Array(messages);
        let (tx, rx) = mpsc::channel();
        self.0
            .worker
            .sender
            .send(Command::RetainInterrupted(
                self.0.id,
                snapshot.to_string(),
                tx,
            ))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))??;
        Ok(())
    }
    fn restart(&mut self) -> Result<Box<dyn ToolConversation>, CoreError> {
        let (tx, rx) = mpsc::channel();
        // Replacement restores its actual transcript immediately afterwards.
        // Do not prefill a throwaway empty conversation or suspend the current
        // native context before the incoming checkpoint has been validated.
        self.0
            .worker
            .sender
            .send(Command::Open(
                self.1.clone(),
                self.2.clone(),
                OpenPreparation::OnRestoreOrSend,
                tx,
            ))
            .map_err(|_| failure("worker-stopped"))?;
        let id = rx.recv().map_err(|_| failure("worker-stopped"))??;
        let mut fresh = ToolChat(
            Chat {
                worker: self.0.worker.clone(),
                id,
            },
            self.1.clone(),
            self.2.clone(),
            false,
        );
        fresh.configure_compaction(self.3)?;
        Ok(Box::new(fresh))
    }
    fn configure_compaction(&mut self, enabled: bool) -> Result<(), CoreError> {
        self.0.configure_compaction(enabled)?;
        self.3 = enabled;
        Ok(())
    }
    fn configure_context(
        &mut self,
        policy: Option<working_context::SharedContextPolicy>,
    ) -> Result<(), CoreError> {
        self.0.configure_context(policy)
    }
    fn context_usage(&mut self) -> Result<Option<working_context::ContextUsage>, CoreError> {
        self.0.context_usage()
    }
    fn import_chat_history(&mut self, history: Vec<(String, String)>) -> Result<(), CoreError> {
        crate::validate_history(&history)?;
        self.import_chat(history.into_iter().map(|(role, text)|
            serde_json::json!({"role": role, "content": [{"type":"text", "text":text}]})).collect())
    }
    fn import_chat_checkpoint(&mut self, context: &str) -> Result<(), CoreError> {
        self.import_chat(ordinary_checkpoint_history(context)?)
    }
    fn set_tools_enabled(&mut self, enabled: bool) -> Result<(), CoreError> {
        let (tx, rx) = mpsc::channel();
        self.0
            .worker
            .sender
            .send(Command::ToolsEnabled(self.0.id, enabled, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn reconfigure(
        &mut self,
        tokens: u32,
        sampling: Option<SamplingOptions>,
    ) -> Result<(), CoreError> {
        self.0.reconfigure(tokens, sampling.clone())?;
        self.1.max_output_tokens = tokens;
        self.1.sampling = sampling;
        Ok(())
    }
    fn export_checkpoint(&mut self) -> Result<String, CoreError> {
        self.checkpoint(None)
    }
    fn restore_checkpoint(&mut self, checkpoint: &str) -> Result<(), CoreError> {
        self.checkpoint(Some(checkpoint.to_owned())).map(|_| ())
    }
    fn send(&mut self, text: &str) -> Result<ToolTurn, CoreError> {
        self.send_message(&CoreMessage::text(text))
    }
    fn send_message(&mut self, message: &CoreMessage) -> Result<ToolTurn, CoreError> {
        message.validate(&self.0.worker.modalities)?;
        self.turn(ToolInput::User(message.clone()))
    }
    fn respond(&mut self, results: Vec<ToolResult>) -> Result<ToolTurn, CoreError> {
        self.turn(ToolInput::Results(results))
    }
    fn send_stream(
        &mut self,
        text: &str,
        consumer: Box<dyn FnMut(String) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<ToolTurn, CoreError> {
        self.send_message_stream(&CoreMessage::text(text), consumer, cancel)
    }
    fn send_message_stream(
        &mut self,
        message: &CoreMessage,
        mut consumer: Box<dyn FnMut(String) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<ToolTurn, CoreError> {
        self.send_message_events(
            message,
            Box::new(move |event| match event {
                ConversationDelta::Text(text) => consumer(text),
                ConversationDelta::Reasoning(_) | ConversationDelta::Progress(_) => true,
            }),
            cancel,
        )
    }
    fn send_message_events(
        &mut self,
        message: &CoreMessage,
        consumer: Box<dyn FnMut(ConversationDelta) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<ToolTurn, CoreError> {
        message.validate(&self.0.worker.modalities)?;
        self.stream(ToolInput::User(message.clone()), consumer, cancel)
    }
    fn respond_stream(
        &mut self,
        results: Vec<ToolResult>,
        mut consumer: Box<dyn FnMut(String) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<ToolTurn, CoreError> {
        self.respond_events(
            results,
            Box::new(move |event| match event {
                ConversationDelta::Text(text) => consumer(text),
                ConversationDelta::Reasoning(_) | ConversationDelta::Progress(_) => true,
            }),
            cancel,
        )
    }
    fn respond_events(
        &mut self,
        results: Vec<ToolResult>,
        consumer: Box<dyn FnMut(ConversationDelta) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<ToolTurn, CoreError> {
        self.stream(ToolInput::Results(results), consumer, cancel)
    }
}
