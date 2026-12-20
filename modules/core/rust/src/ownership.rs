// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Host-scoped, single-flight model ownership, independent of bridge registries.

use crate::{
    Conversation, ConversationOptions, CoreError, CoreMessage, LoadedModel, StreamOutcome,
};
use std::{
    collections::BTreeMap,
    sync::{atomic::AtomicBool, Arc, Condvar, Mutex, Weak},
};

type Engine = Arc<Mutex<Box<dyn LoadedModel>>>;
enum State {
    Loading,
    Ready(Weak<Mutex<Box<dyn LoadedModel>>>),
    Failed(CoreError),
}
struct Entry {
    state: Mutex<State>,
    ready: Condvar,
}

/// Shares compatible loads without retaining unused native engines indefinitely.
///
/// Hosts must key by artifact identity and every engine-affecting setting.
/// Separate pools are independent; keys do not grant authority or verify files.
pub struct ModelPool<K> {
    entries: Mutex<BTreeMap<K, Arc<Entry>>>,
    admission: Option<crate::execution::ExecutionAdmission>,
    admission_wait: std::time::Duration,
}

impl<K> Default for ModelPool<K> {
    fn default() -> Self {
        Self {
            entries: Mutex::new(BTreeMap::new()),
            admission: None,
            admission_wait: std::time::Duration::ZERO,
        }
    }
}

fn unavailable() -> CoreError {
    CoreError::BackendFailure("model-pool-unavailable".into())
}

impl<K: Ord> ModelPool<K> {
    /// Shares cold-load and inference capacity across this pool's models.
    /// Cached leases and single-flight followers do not acquire another slot.
    /// Slots are released before host tool execution. Embedding providers
    /// outside this pool are not admitted by this gate.
    pub fn with_admission(
        admission: crate::execution::ExecutionAdmission,
        admission_wait: std::time::Duration,
    ) -> Self {
        Self {
            admission: Some(admission),
            admission_wait,
            ..Self::default()
        }
    }
    /// Returns an independently releasable lease, initializing once per live key.
    ///
    /// Concurrent waiters receive the same initialization error. A later request
    /// may retry. Native initialization runs outside the pool's directory lock.
    pub fn acquire(
        &self,
        key: K,
        load: impl FnOnce() -> Result<Box<dyn LoadedModel>, CoreError>,
    ) -> Result<SharedModel, CoreError> {
        let (entry, leader) = {
            let mut entries = self.entries.lock().map_err(|_| unavailable())?;
            entries.retain(|_, entry| {
                Arc::strong_count(entry) > 1
                    || match entry.state.lock() {
                        Ok(state) => match &*state {
                            State::Loading => true,
                            State::Ready(engine) => engine.strong_count() > 0,
                            State::Failed(_) => false,
                        },
                        Err(_) => false,
                    }
            });
            match entries.get(&key) {
                Some(entry) => (entry.clone(), false),
                None => {
                    let entry = Arc::new(Entry {
                        state: Mutex::new(State::Loading),
                        ready: Condvar::new(),
                    });
                    entries.insert(key, entry.clone());
                    (entry, true)
                }
            }
        };
        if !leader {
            let mut state = entry.state.lock().map_err(|_| unavailable())?;
            loop {
                match &*state {
                    State::Loading => state = entry.ready.wait(state).map_err(|_| unavailable())?,
                    State::Failed(error) => return Err(error.clone()),
                    State::Ready(engine) => match engine.upgrade() {
                        Some(engine) => {
                            return SharedModel::new(
                                engine,
                                self.admission.clone(),
                                self.admission_wait,
                            )
                        }
                        None => {
                            *state = State::Loading;
                            break;
                        }
                    },
                }
            }
        }
        let mut pending = Pending {
            entry: entry.clone(),
            completed: false,
        };
        // Only the single-flight leader admits initialization. Publish admission
        // failures like loader failures so followers wake and later calls can retry.
        // Keep the permit scoped to native loading, outside directory/state locks.
        let result = (|| {
            let _permit = self
                .admission
                .as_ref()
                .map(|gate| {
                    gate.acquire(&AtomicBool::new(false), self.admission_wait)
                        .map_err(|error| CoreError::BackendFailure(error.to_string()))
                })
                .transpose()?;
            load().map(|model| Arc::new(Mutex::new(model)))
        })();
        {
            let mut state = entry.state.lock().map_err(|_| unavailable())?;
            *state = match &result {
                Ok(engine) => State::Ready(Arc::downgrade(engine)),
                Err(error) => State::Failed(error.clone()),
            };
        }
        pending.completed = true;
        entry.ready.notify_all();
        SharedModel::new(result?, self.admission.clone(), self.admission_wait)
    }

    /// Counts engines retained by model leases or their conversations.
    pub fn live_models(&self) -> Result<usize, CoreError> {
        let entries = self.entries.lock().map_err(|_| unavailable())?;
        let mut count = 0;
        for entry in entries.values() {
            if let State::Ready(engine) = &*entry.state.lock().map_err(|_| unavailable())? {
                count += usize::from(engine.strong_count() > 0);
            }
        }
        Ok(count)
    }
}

struct Pending {
    entry: Arc<Entry>,
    completed: bool,
}
impl Drop for Pending {
    fn drop(&mut self) {
        if !self.completed {
            if let Ok(mut state) = self.entry.state.lock() {
                *state = State::Failed(CoreError::BackendFailure("model-load-aborted".into()));
            }
            self.entry.ready.notify_all();
        }
    }
}

/// An independent owner of a shared model, not a shared conversation history.
#[derive(Clone)]
pub struct SharedModel {
    engine: Engine,
    provider: String,
    admission: Option<crate::execution::ExecutionAdmission>,
    admission_wait: std::time::Duration,
}
impl SharedModel {
    fn new(
        engine: Engine,
        admission: Option<crate::execution::ExecutionAdmission>,
        admission_wait: std::time::Duration,
    ) -> Result<Self, CoreError> {
        let provider = engine
            .lock()
            .map_err(|_| unavailable())?
            .provider_id()
            .to_owned();
        Ok(Self {
            engine,
            provider,
            admission,
            admission_wait,
        })
    }
    fn admit(
        &self,
        cancel: &AtomicBool,
    ) -> Result<Option<crate::execution::ExecutionPermit>, CoreError> {
        self.admission
            .as_ref()
            .map(|gate| {
                gate.acquire(cancel, self.admission_wait)
                    .map_err(|error| CoreError::BackendFailure(error.to_string()))
            })
            .transpose()
    }
}
impl LoadedModel for SharedModel {
    fn provider_id(&self) -> &str {
        &self.provider
    }
    #[cfg(feature = "tools")]
    fn start_tool_conversation_for_restore(
        &self,
        options: ConversationOptions,
        tools: Vec<crate::tools::ToolDefinition>,
    ) -> Result<Box<dyn crate::tools::ToolConversation>, CoreError> {
        let _permit = self.admit(&AtomicBool::new(false))?;
        let conversation = self
            .engine
            .lock()
            .map_err(|_| unavailable())?
            .start_tool_conversation_for_restore(options, tools)?;
        Ok(Box::new(RetainedToolConversation {
            conversation,
            _owner: self.clone(),
        }))
    }
    #[cfg(feature = "tools")]
    fn start_tool_conversation(
        &self,
        options: ConversationOptions,
        tools: Vec<crate::tools::ToolDefinition>,
    ) -> Result<Box<dyn crate::tools::ToolConversation>, CoreError> {
        let _permit = self.admit(&AtomicBool::new(false))?;
        let conversation = self
            .engine
            .lock()
            .map_err(|_| unavailable())?
            .start_tool_conversation(options, tools)?;
        Ok(Box::new(RetainedToolConversation {
            conversation,
            _owner: self.clone(),
        }))
    }
    fn start_conversation(
        &self,
        options: ConversationOptions,
    ) -> Result<Box<dyn Conversation>, CoreError> {
        let _permit = self.admit(&AtomicBool::new(false))?;
        let conversation = self
            .engine
            .lock()
            .map_err(|_| unavailable())?
            .start_conversation(options)?;
        Ok(Box::new(RetainedConversation {
            conversation,
            _owner: self.clone(),
        }))
    }
}
#[cfg(feature = "tools")]
struct RetainedToolConversation {
    conversation: Box<dyn crate::tools::ToolConversation>,
    _owner: SharedModel,
}
#[cfg(feature = "tools")]
impl crate::tools::ToolConversation for RetainedToolConversation {
    fn try_rewind_interrupted_turn(
        &mut self,
        checkpoint: &str,
        message: &CoreMessage,
        partial: &str,
    ) -> Result<bool, CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation
            .try_rewind_interrupted_turn(checkpoint, message, partial)
    }
    #[cfg(feature = "history")]
    fn import_portable_history(
        &mut self,
        history: Vec<crate::history::HistoryTurn>,
    ) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.import_portable_history(history)
    }
    fn restore_checkpoint_with_thinking(
        &mut self,
        checkpoint: &str,
        enabled: bool,
    ) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation
            .restore_checkpoint_with_thinking(checkpoint, enabled)
    }
    fn set_thinking(&mut self, enabled: bool) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.set_thinking(enabled)
    }
    fn send_message_events(
        &mut self,
        message: &CoreMessage,
        consumer: Box<dyn FnMut(crate::ConversationDelta) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<crate::tools::ToolTurn, CoreError> {
        let _permit = self._owner.admit(&cancel)?;
        self.conversation
            .send_message_events(message, consumer, cancel)
    }
    fn respond_events(
        &mut self,
        results: Vec<crate::tools::ToolResult>,
        consumer: Box<dyn FnMut(crate::ConversationDelta) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<crate::tools::ToolTurn, CoreError> {
        let _permit = self._owner.admit(&cancel)?;
        self.conversation.respond_events(results, consumer, cancel)
    }
    fn restore_interrupted_turn(
        &mut self,
        checkpoint: &str,
        message: &CoreMessage,
        partial: &str,
    ) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation
            .restore_interrupted_turn(checkpoint, message, partial)
    }
    fn restart(&mut self) -> Result<Box<dyn crate::tools::ToolConversation>, CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        let conversation = self.conversation.restart()?;
        Ok(Box::new(Self {
            conversation,
            _owner: self._owner.clone(),
        }))
    }
    fn configure_compaction(&mut self, enabled: bool) -> Result<(), CoreError> {
        self.conversation.configure_compaction(enabled)
    }
    fn configure_context(
        &mut self,
        policy: Option<crate::working_context::SharedContextPolicy>,
    ) -> Result<(), CoreError> {
        self.conversation.configure_context(policy)
    }
    fn context_usage(&mut self) -> Result<Option<crate::working_context::ContextUsage>, CoreError> {
        self.conversation.context_usage()
    }
    fn import_chat_history(&mut self, history: Vec<(String, String)>) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.import_chat_history(history)
    }
    fn import_chat_checkpoint(&mut self, context: &str) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.import_chat_checkpoint(context)
    }
    fn set_tools_enabled(&mut self, enabled: bool) -> Result<(), CoreError> {
        self.conversation.set_tools_enabled(enabled)
    }
    fn reconfigure(
        &mut self,
        tokens: u32,
        sampling: Option<crate::SamplingOptions>,
    ) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.reconfigure(tokens, sampling)
    }
    fn export_checkpoint(&mut self) -> Result<String, CoreError> {
        self.conversation.export_checkpoint()
    }
    fn restore_checkpoint(&mut self, checkpoint: &str) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.restore_checkpoint(checkpoint)
    }
    fn send_message(&mut self, message: &CoreMessage) -> Result<crate::tools::ToolTurn, CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.send_message(message)
    }
    fn send_message_stream(
        &mut self,
        message: &CoreMessage,
        consumer: Box<dyn FnMut(String) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<crate::tools::ToolTurn, CoreError> {
        let _permit = self._owner.admit(&cancel)?;
        self.conversation
            .send_message_stream(message, consumer, cancel)
    }
    fn send(&mut self, text: &str) -> Result<crate::tools::ToolTurn, CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.send(text)
    }
    fn respond(
        &mut self,
        results: Vec<crate::tools::ToolResult>,
    ) -> Result<crate::tools::ToolTurn, CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.respond(results)
    }
    fn send_stream(
        &mut self,
        text: &str,
        consumer: Box<dyn FnMut(String) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<crate::tools::ToolTurn, CoreError> {
        let _permit = self._owner.admit(&cancel)?;
        self.conversation.send_stream(text, consumer, cancel)
    }
    fn respond_stream(
        &mut self,
        results: Vec<crate::tools::ToolResult>,
        consumer: Box<dyn FnMut(String) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<crate::tools::ToolTurn, CoreError> {
        let _permit = self._owner.admit(&cancel)?;
        self.conversation.respond_stream(results, consumer, cancel)
    }
}

struct RetainedConversation {
    conversation: Box<dyn Conversation>,
    _owner: SharedModel,
}
impl Conversation for RetainedConversation {
    #[cfg(feature = "history")]
    fn import_portable_history(
        &mut self,
        history: Vec<crate::history::HistoryTurn>,
    ) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.import_portable_history(history)
    }
    fn restore_checkpoint_with_thinking(
        &mut self,
        checkpoint: &str,
        enabled: bool,
    ) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation
            .restore_checkpoint_with_thinking(checkpoint, enabled)
    }
    fn restore_history_with_thinking(
        &mut self,
        messages: Vec<(String, String)>,
        enabled: bool,
    ) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation
            .restore_history_with_thinking(messages, enabled)
    }
    fn set_thinking(&mut self, enabled: bool) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.set_thinking(enabled)
    }
    fn send_message_events(
        &mut self,
        message: &CoreMessage,
        consumer: Box<dyn FnMut(crate::ConversationDelta) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<StreamOutcome, CoreError> {
        let _permit = self._owner.admit(&cancel)?;
        self.conversation
            .send_message_events(message, consumer, cancel)
    }
    fn configure_compaction(&mut self, enabled: bool) -> Result<(), CoreError> {
        self.conversation.configure_compaction(enabled)
    }
    fn configure_context(
        &mut self,
        policy: Option<crate::working_context::SharedContextPolicy>,
    ) -> Result<(), CoreError> {
        self.conversation.configure_context(policy)
    }
    fn context_usage(&mut self) -> Result<Option<crate::working_context::ContextUsage>, CoreError> {
        self.conversation.context_usage()
    }
    fn reconfigure(
        &mut self,
        tokens: u32,
        sampling: Option<crate::SamplingOptions>,
    ) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.reconfigure(tokens, sampling)
    }
    fn send(&mut self, text: &str) -> Result<String, CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.send(text)
    }
    fn send_message(&mut self, message: &CoreMessage) -> Result<String, CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.send_message(message)
    }
    fn history(&mut self) -> Result<Vec<(String, String)>, CoreError> {
        self.conversation.history()
    }
    fn export_checkpoint(&mut self) -> Result<String, CoreError> {
        self.conversation.export_checkpoint()
    }
    fn restore_checkpoint(&mut self, checkpoint: &str) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.restore_checkpoint(checkpoint)
    }
    fn restore_history(&mut self, history: Vec<(String, String)>) -> Result<(), CoreError> {
        let _permit = self._owner.admit(&AtomicBool::new(false))?;
        self.conversation.restore_history(history)
    }
    fn send_stream(
        &mut self,
        text: &str,
        consumer: Box<dyn FnMut(String) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<StreamOutcome, CoreError> {
        let _permit = self._owner.admit(&cancel)?;
        self.conversation.send_stream(text, consumer, cancel)
    }
    fn send_message_stream(
        &mut self,
        message: &CoreMessage,
        consumer: Box<dyn FnMut(String) -> bool + Send>,
        cancel: Arc<AtomicBool>,
    ) -> Result<StreamOutcome, CoreError> {
        let _permit = self._owner.admit(&cancel)?;
        self.conversation
            .send_message_stream(message, consumer, cancel)
    }
}

#[cfg(test)]
mod tests;
