//! Compatibility facade composing the independent Agent module with root services.
use crate::core::{tools::ToolCall, ConversationOptions, LoadedModel};
use crate::session::ContextProvider;
pub use omnix_agent::{
    approval, registry, tool_outcome, AgentError, AgentEvent, AgentReply, AgentSession,
    AllowLocalKnowledge, DenyAll, ToolExecutor, ToolOutcome, ToolPolicy, MAX_AGENT_ROUNDS,
};
use serde_json::Value;
use std::sync::Arc;

struct RootContext(Arc<dyn ContextProvider>);
impl omnix_agent::ContextProvider for RootContext {
    fn retrieve(&self, query: &str) -> Result<Vec<omnix_agent::ContextSource>, AgentError> {
        self.0
            .retrieve(query)
            .map(|sources| {
                sources
                    .into_iter()
                    .map(|source| omnix_agent::ContextSource {
                        title: source.title,
                        content: source.content,
                    })
                    .collect()
            })
            .map_err(|_| AgentError::Execution)
    }
}
pub struct KnowledgeTool(omnix_agent::KnowledgeTool);
impl KnowledgeTool {
    pub fn new(context: Arc<dyn ContextProvider>) -> Self {
        Self(omnix_agent::KnowledgeTool::new(Arc::new(RootContext(
            context,
        ))))
    }
    pub fn definition() -> crate::core::tools::ToolDefinition {
        omnix_agent::KnowledgeTool::definition()
    }
}
impl ToolExecutor for KnowledgeTool {
    fn execute(&mut self, call: &ToolCall) -> Result<Value, AgentError> {
        self.0.execute(call)
    }
}
pub mod intents {
    use super::*;
    pub use omnix_agent::intents::EmailIntentTool;
    pub fn knowledge_intent_session(
        model: &dyn LoadedModel,
        options: ConversationOptions,
        context: Arc<dyn ContextProvider>,
        email: bool,
    ) -> Result<AgentSession, AgentError> {
        omnix_agent::intents::knowledge_intent_session(
            model,
            options,
            Arc::new(RootContext(context)),
            email,
        )
    }
}
pub fn knowledge_session(
    model: &dyn LoadedModel,
    options: ConversationOptions,
    context: Arc<dyn ContextProvider>,
) -> Result<AgentSession, AgentError> {
    intents::knowledge_intent_session(model, options, context, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Context;
    impl ContextProvider for Context {
        fn retrieve(
            &self,
            query: &str,
        ) -> Result<Vec<crate::session::ContextSource>, crate::session::SessionError> {
            assert_eq!(query, "device manual");
            Ok(vec![crate::session::ContextSource {
                title: "Manual".into(),
                content: "Hold reset.".into(),
            }])
        }
    }
    #[test]
    fn root_knowledge_adapter_preserves_authorized_sources() {
        let mut tool = KnowledgeTool::new(Arc::new(Context));
        let result = tool
            .execute(&ToolCall {
                id: "query-1".into(),
                name: "search_knowledge".into(),
                arguments: serde_json::json!({"query":"device manual"}),
            })
            .unwrap();
        assert_eq!(result["sources"][0]["title"], "Manual");
        assert_eq!(result["sources"][0]["content"], "Hold reset.");
    }
}
