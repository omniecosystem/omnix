// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
//! Transport-independent host streaming over the existing root session registry.

use crate::{api::interaction::native, core::CoreMessage, session::KnowledgeUse};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostEvent {
    Delta(crate::core::ConversationDelta),
    Completed,
    Cancelled,
}
impl HostEvent {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Delta(crate::core::ConversationDelta::Text(_)) => "text",
            Self::Delta(crate::core::ConversationDelta::Reasoning(_)) => "reasoning",
            Self::Delta(crate::core::ConversationDelta::Progress(_)) => "progress",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
        }
    }
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Delta(
                crate::core::ConversationDelta::Text(text)
                | crate::core::ConversationDelta::Reasoning(text),
            ) => Some(text),
            Self::Delta(crate::core::ConversationDelta::Progress(phase)) => Some(phase.as_str()),
            _ => None,
        }
    }
    pub fn to_json(&self) -> String {
        match self.text() {
            Some(text) => serde_json::json!({"kind":self.kind(),"text":text}).to_string(),
            None => serde_json::json!({"kind":self.kind()}).to_string(),
        }
    }
}

pub fn knowledge_policy(policy: &str) -> Result<KnowledgeUse, String> {
    match policy {
        "disabled" => Ok(KnowledgeUse::Disabled),
        "ifAvailable" => Ok(KnowledgeUse::IfAvailable),
        "required" => Ok(KnowledgeUse::Required),
        _ => Err("Invalid Knowledge policy".into()),
    }
}

/// Blocks until generation and its callbacks finish. Callers supply a worker thread.
/// Returning false from the callback requests native cancellation. Failed turns
/// return an error, while successful/cancelled turns emit one terminal event.
pub fn stream_message(
    session_id: u64,
    message: &CoreMessage,
    knowledge: KnowledgeUse,
    consumer: Box<dyn FnMut(HostEvent) -> bool + Send>,
) -> Result<(), String> {
    let entry = native::entry(session_id)?;
    let mut session = entry.session.try_lock().map_err(|_| "Session busy")?;
    entry
        .sources
        .lock()
        .map_err(|_| "Sources unavailable")?
        .clear();
    let consumer = Arc::new(Mutex::new(consumer));
    let updates = consumer.clone();
    let result = session
        .as_mut()
        .ok_or("Session closed")?
        .send_message_events(
            message,
            knowledge,
            Box::new(move |event| {
                updates
                    .lock()
                    .is_ok_and(|mut callback| callback(HostEvent::Delta(event)))
            }),
            entry.cancel.clone(),
        );
    let terminal = match result {
        Ok((crate::core::StreamOutcome::Completed, sources)) => {
            *entry.sources.lock().map_err(|_| "Sources unavailable")? = sources;
            HostEvent::Completed
        }
        Ok(_) => {
            session.take();
            HostEvent::Cancelled
        }
        Err(error) => {
            session.take();
            return Err(error.to_string());
        }
    };
    let completed = terminal == HostEvent::Completed;
    let accepted = consumer.lock().map_err(|_| "Stream unavailable")?(terminal);
    if !accepted && completed {
        return Err("Stream closed".into());
    }
    Ok(())
}

#[cfg(test)]
#[path = "hosting_tests.rs"]
mod tests;
