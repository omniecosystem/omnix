use super::*;
use std::sync::{atomic::AtomicUsize, Mutex};

struct Conversation {
    index: usize,
    changed: bool,
    results: Arc<Mutex<Vec<Value>>>,
}
impl Conversation {
    fn next(&mut self) -> ToolTurn {
        let step = self.index % 4;
        self.index += 1;
        if step == 3 {
            return ToolTurn {
                text: "blocked task reported".into(),
                calls: vec![],
            };
        }
        ToolTurn {
            text: String::new(),
            calls: vec![ToolCall {
                id: self.index.to_string(),
                name: "inspect".into(),
                arguments: json!({"query": if self.changed { step } else { 0 }}),
            }],
        }
    }
}
impl ToolConversation for Conversation {
    fn send(&mut self, _: &str) -> Result<ToolTurn, CoreError> {
        Ok(self.next())
    }
    fn respond(&mut self, results: Vec<ToolResult>) -> Result<ToolTurn, CoreError> {
        self.results
            .lock()
            .unwrap()
            .extend(results.into_iter().map(|r| r.value));
        Ok(self.next())
    }
}
struct Executor {
    guard: bool,
    succeeds: bool,
    count: Arc<AtomicUsize>,
}
impl ToolExecutor for Executor {
    fn prevent_repeated_failures(&self) -> bool {
        self.guard
    }
    fn execute(&mut self, _: &ToolCall) -> Result<Value, AgentError> {
        self.count.fetch_add(1, Ordering::SeqCst);
        Ok(json!({"status": if self.succeeds { "succeeded" } else { "failed" }}))
    }
}
struct Allow;
impl ToolPolicy for Allow {
    fn allows(&self, _: &ToolCall) -> bool {
        true
    }
}

#[test]
fn blocked_calls_return_correlated_evidence_without_host_dispatch_and_reset_next_turn() {
    let count = Arc::new(AtomicUsize::new(0));
    let results = Arc::new(Mutex::new(vec![]));
    let mut agent = AgentSession::new(
        Box::new(Conversation {
            index: 0,
            changed: false,
            results: results.clone(),
        }),
        Box::new(Executor {
            guard: true,
            succeeds: false,
            count: count.clone(),
        }),
        Box::new(Allow),
        8,
    )
    .unwrap();
    for turn in 1..=2 {
        let reply = agent.run("inspect", &AtomicBool::new(false)).unwrap();
        assert_eq!(count.load(Ordering::SeqCst), turn * 2);
        assert_eq!(reply.tool_calls, 3);
        assert_eq!(reply.evidence[2].1["status"], "repeat_blocked");
        assert_eq!(
            results.lock().unwrap().last().unwrap()["status"],
            "repeat_blocked"
        );
    }
}

#[test]
fn opt_out_success_and_changed_arguments_preserve_dispatch() {
    for (guard, succeeds, changed) in [
        (false, false, false),
        (true, true, false),
        (true, false, true),
    ] {
        let count = Arc::new(AtomicUsize::new(0));
        let mut agent = AgentSession::new(
            Box::new(Conversation {
                index: 0,
                changed,
                results: Arc::new(Mutex::new(vec![])),
            }),
            Box::new(Executor {
                guard,
                succeeds,
                count: count.clone(),
            }),
            Box::new(Allow),
            8,
        )
        .unwrap();
        assert!(agent.run("inspect", &AtomicBool::new(false)).is_ok());
        assert_eq!(count.load(Ordering::SeqCst), 3);
    }
}
