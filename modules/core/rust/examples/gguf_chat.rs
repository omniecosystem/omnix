// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
use omnix_core::{ConversationOptions, LocalModels};
use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("Provide an absolute trusted GGUF path")?,
    );
    let model = LocalModels::default().load(&path, Default::default())?;
    let mut chat = model.start_conversation(ConversationOptions {
        thinking: false,
        system_prompt: None,
        max_output_tokens: 96,
        sampling: None,
    })?;
    drop(model);
    chat.send_stream(
        "Explain what a rainbow is in one short sentence.",
        Box::new(|text| {
            print!("{text}");
            true
        }),
        Arc::new(AtomicBool::new(false)),
    )?;
    println!();
    Ok(())
}
