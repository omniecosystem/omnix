// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Text chat using the model header and bundled CPU runtime.

#[cfg(all(
    not(target_arch = "wasm32"),
    any(feature = "litertlm", feature = "llamacpp")
))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use omnix_core::{ConversationOptions, LocalModels};
    use std::path::Path;

    let mut args = std::env::args().skip(1);
    let usage = "Usage: local_chat <absolute-model> <prompt> [follow-up ...]";
    let path = args.next().ok_or(usage)?;
    if args.len() == 0 {
        return Err(usage.into());
    }
    let model = LocalModels::default().load(Path::new(&path), Default::default())?;
    let mut chat = model.start_conversation(ConversationOptions {
        thinking: false,
        system_prompt: Some("Answer briefly and clearly.".into()),
        max_output_tokens: 128,
        sampling: None,
    })?;
    for (turn, question) in args.enumerate() {
        println!("Turn {}: {}", turn + 1, chat.send(&question)?);
    }
    drop(chat);
    drop(model);
    println!("Conversation and engine released.");
    Ok(())
}

#[cfg(not(all(
    not(target_arch = "wasm32"),
    any(feature = "litertlm", feature = "llamacpp")
)))]
fn main() {
    eprintln!("This example requires a built-in native runtime.");
}
