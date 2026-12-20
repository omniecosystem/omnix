// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Serialize native operations on the model owner thread.

use super::*;

pub(super) fn run_worker(
    api: &Arc<Api>,
    engine: &Resource<ffi::LiteRtLmEngine>,
    tokens: u32,
    receiver: mpsc::Receiver<Command>,
) {
    let mut chats: BTreeMap<u64, ChatState> = BTreeMap::new();
    let mut next_id = 0u64;
    while let Ok(command) = receiver.recv() {
        let (command, stream, prepare_restore) = match command {
            Command::ToolStream(id, input, consumer, cancel, reply) => (
                Command::Tool(id, input, reply),
                Some((consumer, cancel)),
                true,
            ),
            Command::RetainInterrupted(id, snapshot, reply) => (
                Command::ToolCheckpoint(id, Some(snapshot), None, reply),
                None,
                false,
            ),
            other => (other, None, true),
        };
        match command {
            Command::RewindInterrupted(id, checkpoint, message, partial, reply) => {
                let result = chats
                    .get_mut(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| unsafe {
                        rewind::recover(chat, api, &checkpoint, &message, &partial)
                    });
                let _ = reply.send(result);
            }
            Command::Compaction(id, enabled, reply) => {
                let result = chats
                    .get_mut(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| {
                        if chat.stopped || !chat.pending.is_empty() {
                            return Err(failure("context-policy-requires-completed-turn"));
                        }
                        chat.compaction = enabled;
                        Ok(())
                    });
                let _ = reply.send(result);
            }
            Command::ContextPolicy(id, policy, reply) => {
                let result = chats
                    .get_mut(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| {
                        if chat.stopped || !chat.pending.is_empty() {
                            return Err(failure("context-policy-requires-completed-turn"));
                        }
                        require_context_accounting(policy.as_ref())?;
                        Ok(())
                    });
                let _ = reply.send(result);
            }
            Command::ContextUsage(id, reply) => {
                let _ = reply.send(
                    chats
                        .get(&id)
                        .ok_or_else(|| failure("conversation-closed"))
                        .and_then(|_| Err(failure("context-accounting-unsupported:litertlm"))),
                );
            }
            Command::ImportChat(id, history, reply) => {
                let result = chats
                    .get_mut(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| import_chat_state(chat, history))
                    .and_then(|()| prepare_restored_chat(&mut chats, id, api, engine, tokens));
                let _ = reply.send(result);
            }
            Command::ToolsEnabled(id, enabled, reply) => {
                let result = chats
                    .get(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| validate_tool_switch(chat, enabled))
                    .map(|()| {
                        let chat = chats.get_mut(&id).unwrap();
                        if chat.tools_enabled == enabled {
                            return;
                        }
                        // Rebuild before acknowledging the capability change.
                        suspend_other_chats(&mut chats, id);
                        let chat = chats.get_mut(&id).unwrap();
                        chat.live.take();
                        chat.tools_enabled = enabled;
                    })
                    .and_then(|()| prepare_selected_chat(&mut chats, id, api, engine, tokens));
                let _ = reply.send(result);
            }
            Command::Reconfigure(id, output_tokens, sampling, reply) => {
                let result = chats
                    .get(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| reconfiguration_options(chat, tokens, output_tokens, sampling))
                    .map(|options| {
                        suspend_other_chats(&mut chats, id);
                        let chat = chats.get_mut(&id).unwrap();
                        // Prepare the new settings before returning to the host.
                        chat.live.take();
                        chat.options = options;
                    })
                    .and_then(|()| prepare_selected_chat(&mut chats, id, api, engine, tokens));
                let _ = reply.send(result);
            }
            Command::Thinking(id, enabled, reply) => {
                let result = chats
                    .get_mut(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| {
                        let options = thinking_options(chat, enabled)?;
                        if chat.options.thinking == enabled {
                            return Ok(());
                        }
                        // The native setter applies at conversation creation.
                        // Preserve owned history and the loaded model; reopen
                        // only this native conversation before returning.
                        chat.live.take();
                        chat.options = options;
                        Ok(())
                    })
                    .and_then(|()| prepare_selected_chat(&mut chats, id, api, engine, tokens));
                let _ = reply.send(result);
            }
            Command::ToolStream(..) | Command::RetainInterrupted(..) => {
                unreachable!("normalized above")
            }
            Command::ToolCheckpoint(id, snapshot, thinking, reply) => {
                let restoring = snapshot.is_some();
                let result = chats
                    .get_mut(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| {
                        if !chat.pending.is_empty() || chat.stopped {
                            return Err(failure("tool-history-unbalanced"));
                        }
                        if let Some(snapshot) = snapshot {
                            if !chat.history.is_empty() {
                                return Err(CoreError::InvalidRequest);
                            }
                            // Validate completely before changing native state.
                            let history = if thinking.is_some() {
                                thinking_checkpoint_history(&snapshot, &chat.tools, &chat.options)?
                            } else {
                                tool_checkpoint_history(&snapshot, &chat.tools, &chat.options)?
                            };
                            let enabled = checkpoint_tools_enabled(&snapshot)?;
                            chat.live.take();
                            chat.history_bytes = history.iter().map(|m| m.to_string().len()).sum();
                            chat.history = history;
                            chat.tools_enabled = enabled;
                            if let Some(thinking) = thinking {
                                chat.options.thinking = thinking;
                            }
                            Ok(String::new())
                        } else {
                            let snapshot = tool_checkpoint_enabled(
                                &chat.history,
                                &chat.tools,
                                &chat.options,
                                chat.tools_enabled,
                            );
                            tool_checkpoint_history(&snapshot, &chat.tools, &chat.options)?;
                            Ok(snapshot)
                        }
                    });
                let result = result.and_then(|value| {
                    if restoring && prepare_restore {
                        prepare_restored_chat(&mut chats, id, api, engine, tokens)?;
                    }
                    Ok(value)
                });
                // An invalid snapshot must not destroy a fresh usable conversation.
                let _ = reply.send(result);
            }
            Command::History(id, reply) => {
                let result = chats
                    .get(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| {
                        if !chat.tools.is_empty()
                            || chat.options.thinking
                            || chat.history.iter().any(|message| {
                                message.get("reasoning_content").is_some()
                                    || message["content"].as_array().is_some_and(|parts| {
                                        parts.iter().any(|part| part["type"] != "text")
                                    })
                            })
                        {
                            return Err(failure("media-history-export-unsupported"));
                        }
                        Ok(chat
                            .history
                            .iter()
                            .map(|message| {
                                (
                                    message["role"].as_str().unwrap_or_default().to_string(),
                                    message["content"]
                                        .as_array()
                                        .unwrap()
                                        .iter()
                                        .map(|part| part["text"].as_str().unwrap_or_default())
                                        .collect::<String>(),
                                )
                            })
                            .collect())
                    });
                let _ = reply.send(result);
            }
            Command::Restore(id, messages, thinking, reply) => {
                suspend_other_chats(&mut chats, id);
                let result = chats.get_mut(&id).ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| {
                        if !chat.history.is_empty() { return Err(CoreError::InvalidRequest); }
                        let history: Vec<_> = messages.into_iter().map(|(role, text)|
                            serde_json::json!({"role":role,"content":[{"type":"text","text":text}]})).collect();
                        // The engine permits one live chat. A failed replay must
                        // be reported to the caller, which invalidates this handle.
                        chat.live.take();
                        // Restore owned context before acknowledging readiness.
                        chat.history_bytes = history.iter().map(|message| message.to_string().len()).sum();
                        chat.history = history;
                        chat.stopped = false;
                        if let Some(thinking) = thinking { chat.options.thinking = thinking; }
                        Ok(())
                    })
                    .and_then(|()| prepare_selected_chat(&mut chats, id, api, engine, tokens));
                let _ = reply.send(result);
            }
            Command::Open(options, tools, preparation, reply) => {
                let result = validate_open(chats.len(), tokens, &options)
                    .and_then(|()| unsafe {
                        let live = match preparation {
                            OpenPreparation::Eager => {
                                suspend_other_chats(&mut chats, u64::MAX);
                                Some(open_chat(api, engine, tokens, options.clone(), &[], &tools)?)
                            }
                            OpenPreparation::OnRestoreOrSend => {
                                if api.4 {
                                    log::info!("[Omnix][init] conversation-preparation=deferred-for-restore");
                                }
                                None
                            }
                        };
                        Ok(ChatState {
                            live,
                            options,
                            history: vec![],
                            stopped: false,
                            history_bytes: 0,
                            tools,
                            tools_enabled: true,
                            pending: vec![],
                            compaction: false,
                        })
                    })
                    .and_then(|chat| {
                        next_id = next_id
                            .checked_add(1)
                            .ok_or_else(|| failure("conversation-id-exhausted"))?;
                        chats.insert(next_id, chat);
                        Ok(next_id)
                    });
                let _ = reply.send(result);
            }
            Command::Tool(id, input, reply) => {
                suspend_other_chats(&mut chats, id);
                let result = chats
                    .get_mut(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| unsafe {
                        let completing_tools = matches!(&input, ToolInput::Results(_));
                        let input = encode_tool_input(&input, &chat.pending)?;
                        chat.admit(&input)?;
                        let thinking = chat.options.thinking;
                        let streaming = stream.is_some() || chat.compaction;
                        let (consumer, cancel) = stream.unwrap_or_else(|| {
                            (Box::new(|_| true), Arc::new(AtomicBool::new(false)))
                        });
                        let delivery = compaction::Delivery::new(consumer);
                        let (raw, turn) = recovery::retry_empty_response(
                            !completing_tools,
                            &delivery.emitted,
                            &cancel,
                            |reset| {
                                if reset {
                                    chat.live.take();
                                }
                                let raw = chat.with_completion(
                                    api,
                                    engine,
                                    tokens,
                                    &cancel,
                                    &delivery.answer_emitted,
                                    &input,
                                    delivery.consumer(),
                                    |live| {
                                        if streaming {
                                            completion::generate(
                                                api,
                                                live,
                                                tokens,
                                                &input,
                                                delivery.consumer(),
                                                &cancel,
                                                thinking,
                                            )
                                        } else {
                                            completion::send(api, live, tokens, &input, thinking)
                                        }
                                    },
                                )?;
                                let turn = parse_tool_turn_with_completion(
                                    &raw,
                                    chat.active_tools(),
                                    chat.history.len(),
                                    completing_tools,
                                )?;
                                Ok((raw, turn))
                            },
                        )?;
                        if chat.history.len() + 2 > 200
                            || chat
                                .history_bytes
                                .saturating_add(input.to_string().len())
                                .saturating_add(raw.to_string().len())
                                > 64 * 1024 * 1024
                        {
                            return Err(failure("conversation-history-limit"));
                        }
                        chat.history_bytes += input.to_string().len() + raw.to_string().len();
                        // Preserve complete native assistant calls and role=tool results for replay.
                        chat.history.push(input);
                        chat.history.push(raw);
                        chat.pending = turn.calls.clone();
                        Ok(turn)
                    });
                // A cancelled handle stays stopped until optional native rewind
                // validates it. Other failures invalidate the conversation.
                if result.is_err()
                    && !(api.7.is_some()
                        && matches!(&result,
                    Err(CoreError::BackendFailure(code)) if code == "generation-cancelled"))
                {
                    chats.remove(&id);
                } else if result.is_err() {
                    if let Some(chat) = chats.get_mut(&id) {
                        chat.stopped = true;
                    }
                }
                let _ = reply.send(result);
            }
            Command::Send(id, message, reply) => {
                suspend_other_chats(&mut chats, id);
                let result = chats
                    .get_mut(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| unsafe {
                        let input = encode_input(&message);
                        chat.admit(&input)?;
                        let thinking = chat.options.thinking;
                        let streaming = chat.compaction;
                        let cancel = Arc::new(AtomicBool::new(false));
                        let emitted = AtomicBool::new(false);
                        let raw = chat.with_completion(
                            api,
                            engine,
                            tokens,
                            &cancel,
                            &emitted,
                            &input,
                            Box::new(|_| true),
                            |live| {
                                if streaming {
                                    completion::generate(
                                        api,
                                        live,
                                        tokens,
                                        &input,
                                        Box::new(|_| true),
                                        &cancel,
                                        thinking,
                                    )
                                } else {
                                    completion::send(api, live, tokens, &input, thinking)
                                }
                            },
                        )?;
                        let reply = parse_reply(&raw.to_string())?;
                        let content = response_content(&raw, false)?;
                        chat.record_content(input, &content);
                        Ok(reply)
                    });
                // Native failure may have partially mutated history. Fail closed:
                // do not allow another turn on a possibly inconsistent session.
                if result.is_err() {
                    chats.remove(&id);
                }
                let _ = reply.send(result);
            }
            Command::Stream(id, message, mut consumer, cancel, reply) => {
                if !cancel.load(Ordering::Acquire) {
                    suspend_other_chats(&mut chats, id);
                }
                let result = chats
                    .get_mut(&id)
                    .ok_or_else(|| failure("conversation-closed"))
                    .and_then(|chat| unsafe {
                        if cancel.load(Ordering::Acquire) {
                            return Ok(StreamOutcome::Cancelled);
                        }
                        let input = encode_input(&message);
                        chat.admit(&input)?;
                        let delivery = compaction::Delivery::new(std::mem::replace(
                            &mut consumer,
                            Box::new(|_| false),
                        ));
                        let thinking = chat.options.thinking;
                        let raw = chat.with_completion(
                            api,
                            engine,
                            tokens,
                            &cancel,
                            &delivery.answer_emitted,
                            &input,
                            delivery.consumer(),
                            |live| {
                                let (outcome, content) = stream_input_events(
                                    api,
                                    live,
                                    &input,
                                    &mut delivery.consumer(),
                                    &cancel,
                                    thinking,
                                )?;
                                let mut raw = serde_json::json!({"role":"assistant", "content":[{"type":"text","text":content.text}], "reasoning_content":content.reasoning});
                                if outcome == StreamOutcome::Cancelled {
                                    raw["_omnixCancelled"] = serde_json::json!(true);
                                    Ok(raw)
                                } else {
                                    completion::mark(api, live, tokens, raw)
                                }
                            },
                        )?;
                        let output = response_content(&raw, false)?;
                        let outcome = if cancel.load(Ordering::Acquire) {
                            StreamOutcome::Cancelled
                        } else {
                            StreamOutcome::Completed
                        };
                        chat.record_content(input, &output);
                        chat.stopped = outcome == StreamOutcome::Cancelled;
                        Ok(outcome)
                    });
                if result.is_err() {
                    chats.remove(&id);
                }
                let _ = reply.send(result);
            }
            Command::Close(id) => {
                chats.remove(&id);
            }
            Command::Shutdown => break,
        }
    }
}
