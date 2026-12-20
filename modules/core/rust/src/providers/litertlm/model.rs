// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Loaded model operations.

use super::*;

impl LoadedModel for Model {
    fn provider_id(&self) -> &str {
        &self.0.provider_id
    }
    fn start_conversation(
        &self,
        options: ConversationOptions,
    ) -> Result<Box<dyn Conversation>, CoreError> {
        let (tx, rx) = mpsc::channel();
        self.0
            .sender
            .send(Command::Open(options, vec![], OpenPreparation::Eager, tx))
            .map_err(|_| failure("worker-stopped"))?;
        let id = rx.recv().map_err(|_| failure("worker-stopped"))??;
        Ok(Box::new(Chat {
            worker: self.0.clone(),
            id,
        }))
    }
    fn start_tool_conversation(
        &self,
        options: ConversationOptions,
        tools: Vec<ToolDefinition>,
    ) -> Result<Box<dyn ToolConversation>, CoreError> {
        self.open_tools(options, tools, OpenPreparation::Eager)
    }
    fn start_tool_conversation_for_restore(
        &self,
        options: ConversationOptions,
        tools: Vec<ToolDefinition>,
    ) -> Result<Box<dyn ToolConversation>, CoreError> {
        self.open_tools(options, tools, OpenPreparation::OnRestoreOrSend)
    }
}
impl Model {
    fn open_tools(
        &self,
        options: ConversationOptions,
        tools: Vec<ToolDefinition>,
        preparation: OpenPreparation,
    ) -> Result<Box<dyn ToolConversation>, CoreError> {
        crate::tools::validate_definitions(&tools)?;
        let (tx, rx) = mpsc::channel();
        self.0
            .sender
            .send(Command::Open(
                options.clone(),
                tools.clone(),
                preparation,
                tx,
            ))
            .map_err(|_| failure("worker-stopped"))?;
        let id = rx.recv().map_err(|_| failure("worker-stopped"))??;
        Ok(Box::new(ToolChat(
            Chat {
                worker: self.0.clone(),
                id,
            },
            options,
            tools,
            false,
        )))
    }
}
