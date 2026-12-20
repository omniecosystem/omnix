// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Logical conversation requests and cleanup.

use super::*;

impl Conversation for Chat {
    fn configure_compaction(&mut self, enabled: bool) -> Result<(), CoreError> {
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::Compaction(self.id, enabled, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn import_portable_history(
        &mut self,
        history: Vec<crate::history::HistoryTurn>,
    ) -> Result<(), CoreError> {
        let history = portable_native_history(&history, &self.worker.modalities)?;
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::ImportChat(self.id, history, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn restore_checkpoint_with_thinking(
        &mut self,
        checkpoint: &str,
        enabled: bool,
    ) -> Result<(), CoreError> {
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::ToolCheckpoint(
                self.id,
                Some(checkpoint.to_owned()),
                Some(enabled),
                tx,
            ))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv()
            .map_err(|_| failure("worker-stopped"))?
            .map(|_| ())
    }
    fn restore_history_with_thinking(
        &mut self,
        messages: Vec<(String, String)>,
        enabled: bool,
    ) -> Result<(), CoreError> {
        crate::validate_history(&messages)?;
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::Restore(self.id, messages, Some(enabled), tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn set_thinking(&mut self, enabled: bool) -> Result<(), CoreError> {
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::Thinking(self.id, enabled, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn configure_context(
        &mut self,
        policy: Option<working_context::SharedContextPolicy>,
    ) -> Result<(), CoreError> {
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::ContextPolicy(self.id, policy, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn context_usage(&mut self) -> Result<Option<working_context::ContextUsage>, CoreError> {
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::ContextUsage(self.id, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn export_checkpoint(&mut self) -> Result<String, CoreError> {
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::ToolCheckpoint(self.id, None, None, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn restore_checkpoint(&mut self, checkpoint: &str) -> Result<(), CoreError> {
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::ToolCheckpoint(
                self.id,
                Some(checkpoint.to_owned()),
                None,
                tx,
            ))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv()
            .map_err(|_| failure("worker-stopped"))?
            .map(|_| ())
    }
    fn reconfigure(
        &mut self,
        tokens: u32,
        sampling: Option<SamplingOptions>,
    ) -> Result<(), CoreError> {
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::Reconfigure(self.id, tokens, sampling, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn history(&mut self) -> Result<Vec<(String, String)>, CoreError> {
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::History(self.id, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }

    fn restore_history(&mut self, messages: Vec<(String, String)>) -> Result<(), CoreError> {
        crate::validate_history(&messages)?;
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::Restore(self.id, messages, None, tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
    fn send(&mut self, text: &str) -> Result<String, CoreError> {
        self.send_message(&CoreMessage::text(text))
    }

    fn send_message(&mut self, message: &CoreMessage) -> Result<String, CoreError> {
        message.validate(&self.worker.modalities)?;
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::Send(self.id, message.clone(), tx))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }

    fn send_stream(
        &mut self,
        text: &str,
        consumer: Box<dyn FnMut(String) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<StreamOutcome, CoreError> {
        self.send_message_stream(&CoreMessage::text(text), consumer, cancel)
    }

    fn send_message_stream(
        &mut self,
        message: &CoreMessage,
        mut consumer: Box<dyn FnMut(String) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<StreamOutcome, CoreError> {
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
    ) -> Result<StreamOutcome, CoreError> {
        message.validate(&self.worker.modalities)?;
        let (tx, rx) = mpsc::channel();
        self.worker
            .sender
            .send(Command::Stream(
                self.id,
                message.clone(),
                consumer,
                cancel,
                tx,
            ))
            .map_err(|_| failure("worker-stopped"))?;
        rx.recv().map_err(|_| failure("worker-stopped"))?
    }
}
impl Drop for Chat {
    fn drop(&mut self) {
        let _ = self.worker.sender.send(Command::Close(self.id));
    }
}
