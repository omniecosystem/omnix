// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Process-local bridge handles. Native resource ownership remains in Omnix Core.

mod conversations;
mod models;
pub(crate) use conversations::*;
pub(crate) use models::*;

use omnix_core::{Conversation, LoadedModel};
use std::sync::atomic::AtomicU64;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
};

type Model = Arc<Mutex<Option<Box<dyn LoadedModel>>>>;
struct ChatState {
    slot: Mutex<Option<Box<dyn Conversation>>>,
    cancel: Arc<AtomicBool>,
    streaming: Mutex<bool>,
}
type Chat = Arc<ChatState>;
struct StreamLease(Chat);
impl Drop for StreamLease {
    fn drop(&mut self) {
        if let Ok(mut active) = self.0.streaming.lock() {
            *active = false;
        }
    }
}
static MODELS: OnceLock<Mutex<HashMap<u64, Model>>> = OnceLock::new();
static CHATS: OnceLock<Mutex<HashMap<u64, Chat>>> = OnceLock::new();
static NEXT: AtomicU64 = AtomicU64::new(1);
fn next_id() -> Result<u64, String> {
    NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .map_err(|_| "Core handle space exhausted".into())
}
fn models() -> &'static Mutex<HashMap<u64, Model>> {
    MODELS.get_or_init(|| Mutex::new(HashMap::new()))
}
fn chats() -> &'static Mutex<HashMap<u64, Chat>> {
    CHATS.get_or_init(|| Mutex::new(HashMap::new()))
}
pub(crate) async fn close_model(id: u64) -> Result<(), String> {
    let model = models()
        .lock()
        .map_err(|_| "Core registry unavailable")?
        .remove(&id);
    tokio::task::spawn_blocking(move || {
        if let Some(model) = model {
            model.lock().map_err(|_| "Model unavailable")?.take();
        }
        Ok(())
    })
    .await
    .map_err(|_| "Core worker failed")?
}

pub(crate) async fn close_chat(id: u64) -> Result<(), String> {
    let chat = chats()
        .lock()
        .map_err(|_| "Core registry unavailable")?
        .remove(&id);
    tokio::task::spawn_blocking(move || {
        if let Some(chat) = chat {
            chat.cancel.store(true, Ordering::Release);
            chat.slot
                .lock()
                .map_err(|_| "Conversation unavailable")?
                .take();
        }
        Ok(())
    })
    .await
    .map_err(|_| "Core worker failed")?
}
