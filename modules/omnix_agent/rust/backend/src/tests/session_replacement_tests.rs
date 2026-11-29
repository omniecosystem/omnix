use super::*;

struct FreshOnlyContext {
    model: Arc<std::sync::atomic::AtomicUsize>,
    history: String,
    thinking: bool,
}
impl ToolConversation for FreshOnlyContext {
    fn restart(&mut self) -> Result<Box<dyn ToolConversation>, CoreError> {
        self.model.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(Self {
            model: self.model.clone(),
            history: String::new(),
            thinking: false,
        }))
    }
    fn restore_checkpoint(&mut self, context: &str) -> Result<(), CoreError> {
        if !self.history.is_empty() || context == "invalid" {
            return Err(CoreError::InvalidRequest);
        }
        self.history = context.into();
        Ok(())
    }
    fn restore_checkpoint_with_thinking(
        &mut self,
        context: &str,
        enabled: bool,
    ) -> Result<(), CoreError> {
        self.restore_checkpoint(context)?;
        self.thinking = enabled;
        Ok(())
    }
    fn import_chat_history(&mut self, history: Vec<(String, String)>) -> Result<(), CoreError> {
        if !self.history.is_empty() {
            return Err(CoreError::InvalidRequest);
        }
        self.history = serde_json::to_string(&history).unwrap();
        Ok(())
    }
    fn export_checkpoint(&mut self) -> Result<String, CoreError> {
        Ok(format!("{}:{}", self.history, self.thinking))
    }
    fn send(&mut self, _: &str) -> Result<ToolTurn, CoreError> {
        panic!("replacement must not generate")
    }
    fn respond(&mut self, _: Vec<ToolResult>) -> Result<ToolTurn, CoreError> {
        panic!("replacement must not continue tools")
    }
}
struct NoActions;
impl ToolExecutor for NoActions {
    fn execute(&mut self, _: &ToolCall) -> Result<Value, AgentError> {
        panic!("replacement must not execute tools")
    }
}
impl ToolPolicy for NoActions {
    fn allows(&self, _: &ToolCall) -> bool {
        panic!("replacement must not request authority")
    }
}
#[test]
fn unsupported_replacement_keeps_current_conversation_usable() {
    let mut agent = AgentSession::new(
        Box::new(Chat(VecDeque::from([ToolTurn {
            text: "still usable".into(),
            calls: vec![],
        }]))),
        Box::new(NoActions),
        Box::new(NoActions),
        2,
    )
    .unwrap();
    assert!(matches!(
        agent.replace_checkpoint("saved", None),
        Err(AgentError::Core(CoreError::BackendFailure(_)))
    ));
    assert!(agent.is_usable());
    assert_eq!(
        agent.run("continue", &AtomicBool::new(false)).unwrap().text,
        "still usable"
    );
}
#[test]
fn checkpoint_replacement_uses_fresh_context_on_shared_model_and_preserves_failed_restore() {
    for thinking in [None, Some(false), Some(true)] {
        let model = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut agent = AgentSession::new(
            Box::new(FreshOnlyContext {
                model: model.clone(),
                history: "original".into(),
                thinking: false,
            }),
            Box::new(NoActions),
            Box::new(NoActions),
            2,
        )
        .unwrap();
        // The low-level operation retains its fresh-only contract.
        assert!(agent.restore_checkpoint("a").is_err());
        for context in ["a", "b", "a"] {
            agent.replace_checkpoint(context, thinking).unwrap();
            assert_eq!(
                agent.export_checkpoint().unwrap(),
                format!("{context}:{}", thinking.unwrap_or(false))
            );
            assert_eq!(Arc::strong_count(&model), 2);
        }
        let before = agent.export_checkpoint().unwrap();
        assert!(agent.replace_checkpoint("invalid", thinking).is_err());
        assert_eq!(agent.export_checkpoint().unwrap(), before);
        assert_eq!(model.load(Ordering::SeqCst), 4);
        assert_eq!(Arc::strong_count(&model), 2);
    }
}
#[test]
fn ordinary_history_replacement_and_reset_use_fresh_context_without_losing_old_context_on_failure()
{
    let model = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut agent = AgentSession::new(
        Box::new(FreshOnlyContext {
            model: model.clone(),
            history: "original".into(),
            thinking: false,
        }),
        Box::new(NoActions),
        Box::new(NoActions),
        2,
    )
    .unwrap();
    for messages in [r#"[["user","hello"],["assistant","hi"]]"#, "[]"] {
        agent
            .replace_chat_history(&format!(r#"{{"version":1,"messages":{messages}}}"#))
            .unwrap();
        assert_eq!(
            agent.export_checkpoint().unwrap(),
            format!("{messages}:false")
        );
    }
    let before = agent.export_checkpoint().unwrap();
    assert!(agent.replace_chat_history("invalid").is_err());
    assert_eq!(agent.export_checkpoint().unwrap(), before);
    assert_eq!(Arc::strong_count(&model), 2);
}
