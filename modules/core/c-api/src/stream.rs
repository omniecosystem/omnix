// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::{result, OmnixCancellation, OmnixConversation, OmnixPart, TextCallback};
use omnix_core::{conversation::ConversationDelta, CoreError};
use omnix_core::{CoreMessage, MessagePart, StreamOutcome};
use std::ffi::{c_char, c_void};
use std::sync::mpsc::sync_channel;

pub type EventCallback = unsafe extern "C" fn(*mut c_void, u32, *const u8, usize) -> bool;

enum Delivery {
    Runtime(Option<TextCallback>),
    Caller(Option<TextCallback>),
    Events(Option<EventCallback>),
}

fn payload(delta: &ConversationDelta) -> (u32, &str) {
    match delta {
        ConversationDelta::Text(text) => (0, text),
        ConversationDelta::Reasoning(text) => (1, text),
        ConversationDelta::Progress(phase) => (2, phase.as_str()),
    }
}

/// # Safety
/// Provide live handles, valid parts and an exclusive conversation for the
/// call. The callback must consume borrowed bytes synchronously and never unwind.
#[no_mangle]
pub unsafe extern "C" fn omnix_conversation_send(
    conversation: *mut OmnixConversation,
    parts: *const OmnixPart,
    count: usize,
    cancel: *const OmnixCancellation,
    callback: Option<TextCallback>,
    user: *mut c_void,
    error: *mut *mut c_char,
) -> i32 {
    unsafe {
        send(
            conversation,
            parts,
            count,
            cancel,
            Delivery::Runtime(callback),
            user,
            error,
        )
    }
}

/// # Safety
/// Provide live handles, valid parts and an exclusive conversation for the
/// call. The callback must consume borrowed bytes synchronously and never unwind.
#[no_mangle]
pub unsafe extern "C" fn omnix_conversation_send_on_caller(
    conversation: *mut OmnixConversation,
    parts: *const OmnixPart,
    count: usize,
    cancel: *const OmnixCancellation,
    callback: Option<TextCallback>,
    user: *mut c_void,
    error: *mut *mut c_char,
) -> i32 {
    unsafe {
        send(
            conversation,
            parts,
            count,
            cancel,
            Delivery::Caller(callback),
            user,
            error,
        )
    }
}

/// # Safety
/// Provide live handles, valid parts and an exclusive conversation for the
/// call. The callback must consume borrowed bytes synchronously and never unwind.
#[no_mangle]
pub unsafe extern "C" fn omnix_conversation_send_events_on_caller(
    conversation: *mut OmnixConversation,
    parts: *const OmnixPart,
    count: usize,
    cancel: *const OmnixCancellation,
    callback: Option<EventCallback>,
    user: *mut c_void,
    error: *mut *mut c_char,
) -> i32 {
    unsafe {
        send(
            conversation,
            parts,
            count,
            cancel,
            Delivery::Events(callback),
            user,
            error,
        )
    }
}

unsafe fn send(
    conversation: *mut OmnixConversation,
    parts: *const OmnixPart,
    count: usize,
    cancel: *const OmnixCancellation,
    delivery: Delivery,
    user: *mut c_void,
    error: *mut *mut c_char,
) -> i32 {
    result(unsafe { error.as_mut() }, -1, || {
        let conversation = unsafe { conversation.as_mut() }.ok_or(CoreError::InvalidRequest)?;
        let cancel = unsafe { cancel.as_ref() }.ok_or(CoreError::InvalidRequest)?;
        if parts.is_null() || !(1..=16).contains(&count) {
            return Err(CoreError::InvalidRequest);
        }
        let input = unsafe { std::slice::from_raw_parts(parts, count) };
        let mut owned = Vec::with_capacity(count);
        for part in input {
            let limit = match part.kind {
                0 => 1 << 20,
                1 => 8 << 20,
                2 => 2 << 20,
                _ => return Err(CoreError::InvalidRequest),
            };
            if part.data.is_null() || part.size == 0 || part.size > limit {
                return Err(CoreError::InvalidRequest);
            }
            let bytes = unsafe { std::slice::from_raw_parts(part.data, part.size) };
            owned.push(match part.kind {
                0 => MessagePart::Text(
                    std::str::from_utf8(bytes)
                        .map_err(|_| CoreError::InvalidRequest)?
                        .to_owned(),
                ),
                1 => MessagePart::Image(bytes.to_vec()),
                _ => MessagePart::Audio(bytes.to_vec()),
            });
        }
        let message = CoreMessage { parts: owned };
        let outcome = match delivery {
            Delivery::Runtime(Some(callback)) => {
                let user = user as usize;
                conversation.0.send_message_stream(
                    &message,
                    Box::new(move |text| unsafe {
                        callback(user as *mut c_void, text.as_ptr(), text.len())
                    }),
                    cancel.0.clone(),
                )?
            }
            Delivery::Caller(Some(callback)) => relay(
                |consumer| {
                    conversation
                        .0
                        .send_message_stream(&message, consumer, cancel.0.clone())
                },
                |text| unsafe { callback(user, text.as_ptr(), text.len()) },
            )?,
            Delivery::Events(Some(callback)) => relay(
                |consumer| {
                    conversation
                        .0
                        .send_message_events(&message, consumer, cancel.0.clone())
                },
                |event| {
                    let (kind, text) = payload(event);
                    unsafe { callback(user, kind, text.as_ptr(), text.len()) }
                },
            )?,
            _ => return Err(CoreError::InvalidRequest),
        };
        Ok(match outcome {
            StreamOutcome::Completed => 0,
            StreamOutcome::Cancelled => 1,
        })
    })
}

// Keep the host callback and its context on the calling thread. Each chunk
// must be acknowledged before the provider can continue. No unbounded queue.
fn relay<T: Send + 'static>(
    stream: impl FnOnce(Box<dyn FnMut(T) -> bool + Send>) -> Result<StreamOutcome, CoreError> + Send,
    mut consume: impl FnMut(&T) -> bool,
) -> Result<StreamOutcome, CoreError> {
    std::thread::scope(|scope| {
        let (chunks, received) = sync_channel::<Option<T>>(0);
        let (answers, accepted) = sync_channel(0);
        let worker = scope.spawn(move || {
            // A provider may keep its callback after returning. Signal completion
            // explicitly instead of waiting for every sender to be dropped.
            let sender = chunks.clone();
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                stream(Box::new(move |text| {
                    sender.send(Some(text)).is_ok() && accepted.recv().unwrap_or(false)
                }))
            }));
            let _ = chunks.send(None);
            outcome.unwrap_or_else(|_| Err(CoreError::BackendFailure("stream-worker-panic".into())))
        });
        while let Ok(Some(text)) = received.recv() {
            let more = consume(&text);
            if answers.send(more).is_err() || !more {
                break;
            }
        }
        drop(received);
        worker
            .join()
            .map_err(|_| CoreError::BackendFailure("stream-worker-panic".into()))?
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_keep_provider_channels_separate() {
        use omnix_core::conversation::RecoveryPhase;
        assert_eq!(payload(&ConversationDelta::Text("a".into())), (0, "a"));
        assert_eq!(payload(&ConversationDelta::Reasoning("b".into())), (1, "b"));
        assert_eq!(
            payload(&ConversationDelta::Progress(
                RecoveryPhase::RestoringContext
            )),
            (2, "restoringContext")
        );
    }

    #[test]
    fn delivers_on_caller_and_propagates_stop() {
        let caller = std::thread::current().id();
        let mut chunks = Vec::new();
        let outcome = relay::<String>(
            |mut emit| {
                assert_ne!(std::thread::current().id(), caller);
                assert!(emit("first".into()));
                assert!(!emit("second".into()));
                Ok(StreamOutcome::Cancelled)
            },
            |text| {
                assert_eq!(std::thread::current().id(), caller);
                chunks.push(text.to_owned());
                chunks.len() < 2
            },
        )
        .unwrap();
        assert_eq!(chunks, ["first", "second"]);
        assert_eq!(outcome, StreamOutcome::Cancelled);
    }

    #[test]
    fn preserves_failure_before_first_chunk() {
        let result = relay::<String>(|_| Err(CoreError::InvalidRequest), |_| unreachable!());
        assert!(matches!(result, Err(CoreError::InvalidRequest)));
    }

    #[test]
    fn returning_ends_delivery_even_if_provider_retains_callback() {
        let mut retained = None;
        let outcome = relay::<String>(
            |emit| {
                retained = Some(emit);
                Ok(StreamOutcome::Completed)
            },
            |_| unreachable!(),
        )
        .unwrap();
        assert_eq!(outcome, StreamOutcome::Completed);
        assert!(!retained.unwrap()("late".into()));
    }
}
