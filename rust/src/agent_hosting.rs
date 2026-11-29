// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
//! Host transports share the native catalogue, authority checks and Agent loop.
use std::sync::{Arc, Mutex};

type EventConsumer = Box<dyn FnMut(String) -> bool + Send>;

#[derive(Clone)]
pub(crate) struct EventSink(Arc<Mutex<EventConsumer>>);
impl EventSink {
    pub(crate) fn new(callback: impl FnMut(String) -> bool + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(Box::new(callback))))
    }
    #[cfg(feature = "agent")]
    pub(crate) fn add(&self, event: String) -> Result<(), ()> {
        if self.0.lock().map_err(|_| ())?(event) {
            Ok(())
        } else {
            Err(())
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[cfg(feature = "agent")]
pub fn open<F, Fut>(
    engine: u64,
    path: String,
    instructions: Option<String>,
    limit: u32,
    sampling: Option<String>,
    thinking: bool,
    registration: String,
    execute: F,
) -> Result<u64, String>
where
    F: Fn(String) -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = String> + Send + 'static,
{
    let sampling: Option<crate::core::SamplingOptions> = sampling
        .as_deref()
        .map(|raw| serde_json::from_str(raw).map_err(|_| "Invalid sampling configuration"))
        .transpose()?;
    if let Some(sampling) = &sampling {
        sampling.validate().map_err(|e| e.to_string())?;
    }
    let (registry, grants, discovery, media, rounds) =
        crate::api::agent_extensions::registered_tools(Some(engine), registration, execute)?;
    crate::api::agent::native::open(
        engine,
        path,
        instructions,
        limit,
        false,
        Some((registry, grants, discovery, rounds)),
        media,
        sampling,
        thinking,
    )
}

#[cfg(feature = "agent")]
pub fn stream(
    agent: u64,
    parts: Vec<crate::api::input::InteractionInputPart>,
    consumer: impl FnMut(String) -> bool + Send + 'static,
) -> Result<(), String> {
    crate::api::agent::agent_stream_inner(agent, None, Some(parts), consumer)
}
