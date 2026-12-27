use super::*;
use std::{
    collections::VecDeque,
    sync::{atomic::AtomicUsize, Mutex},
};

struct Script {
    turns: VecDeque<ToolTurn>,
    prompts: Arc<Mutex<Vec<String>>>,
}
impl ToolConversation for Script {
    fn send(&mut self, text: &str) -> Result<ToolTurn, CoreError> {
        self.prompts.lock().unwrap().push(text.into());
        Ok(self.turns.pop_front().expect("inference must be bounded"))
    }
    fn respond(&mut self, results: Vec<ToolResult>) -> Result<ToolTurn, CoreError> {
        assert_eq!(results.len(), 1);
        self.send("")
    }
}
struct Executor {
    enabled: bool,
    count: Arc<AtomicUsize>,
}
impl ToolExecutor for Executor {
    fn continue_after_silent_tool_result(&self) -> bool {
        self.enabled
    }
    fn requires_final_answer(&self) -> bool {
        true
    }
    fn execute(&mut self, _: &ToolCall) -> Result<Value, AgentError> {
        self.count.fetch_add(1, Ordering::SeqCst);
        Ok(json!({"status":"succeeded"}))
    }
}
struct Policy(bool);
impl ToolPolicy for Policy {
    fn allows(&self, call: &ToolCall) -> bool {
        self.0 || call.name != "act"
    }
}

#[test]
fn denied_or_uncertain_tool_results_do_not_prompt_continuation() {
    struct Refused(&'static str);
    impl ToolExecutor for Refused {
        fn continue_after_silent_tool_result(&self) -> bool {
            true
        }
        fn requires_final_answer(&self) -> bool {
            true
        }
        fn execute(&mut self, _: &ToolCall) -> Result<Value, AgentError> {
            Ok(json!({"status":self.0}))
        }
    }
    for status in [
        "denied",
        "failed",
        "interrupted",
        "uncertain",
        "unavailable",
    ] {
        let prompts = Arc::new(Mutex::new(vec![]));
        let mut session = AgentSession::new(
            Box::new(Script {
                turns: VecDeque::from([call("observe"), text(""), text("Blocked")]),
                prompts: prompts.clone(),
            }),
            Box::new(Refused(status)),
            Box::new(Policy(true)),
            8,
        )
        .unwrap();
        assert_eq!(
            session.run("Task", &AtomicBool::new(false)).unwrap().text,
            "Blocked"
        );
        assert!(!prompts
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.contains("Continue the original user task")));
    }
}
fn call(name: &str) -> ToolTurn {
    ToolTurn {
        text: String::new(),
        calls: vec![ToolCall {
            id: name.into(),
            name: name.into(),
            arguments: json!({}),
        }],
    }
}
fn text(value: &str) -> ToolTurn {
    ToolTurn {
        text: value.into(),
        calls: vec![],
    }
}

#[test]
fn silent_observations_can_continue_before_final_prose_without_replaying_calls() {
    for allowed in [false, true] {
        let count = Arc::new(AtomicUsize::new(0));
        let prompts = Arc::new(Mutex::new(vec![]));
        let mut session = AgentSession::new(
            Box::new(Script {
                turns: VecDeque::from([
                    call("observe"),
                    text(""),
                    call("inspect"),
                    text(""),
                    call("act"),
                    text("Verified result"),
                ]),
                prompts: prompts.clone(),
            }),
            Box::new(Executor {
                enabled: true,
                count: count.clone(),
            }),
            Box::new(Policy(allowed)),
            3,
        )
        .unwrap();
        let result = session.run("Complete the task", &AtomicBool::new(false));
        if allowed {
            let reply = result.unwrap();
            assert_eq!(reply.text, "Verified result");
            assert_eq!(reply.tool_calls, 3);
            assert_eq!(count.load(Ordering::SeqCst), 3);
        } else {
            assert!(matches!(result, Err(AgentError::Denied)));
            assert_eq!(count.load(Ordering::SeqCst), 2);
        }
        assert_eq!(
            prompts
                .lock()
                .unwrap()
                .iter()
                .filter(|p| p.contains("Continue the original user task"))
                .count(),
            2
        );
    }
}

#[test]
fn still_silent_after_one_continuation_reaches_executor_free_fallback() {
    let count = Arc::new(AtomicUsize::new(0));
    let prompts = Arc::new(Mutex::new(vec![]));
    let mut session = AgentSession::new(
        Box::new(Script {
            turns: VecDeque::from([call("observe"), text(""), text(""), text("Blocked")]),
            prompts: prompts.clone(),
        }),
        Box::new(Executor {
            enabled: true,
            count: count.clone(),
        }),
        Box::new(Policy(true)),
        8,
    )
    .unwrap();
    assert_eq!(
        session.run("Task", &AtomicBool::new(false)).unwrap().text,
        "Blocked"
    );
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(
        prompts
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.contains("Continue the original user task"))
            .count(),
        1
    );
}

#[test]
fn default_and_exhausted_round_budget_do_not_enable_task_continuation() {
    for (enabled, rounds) in [(false, 8), (true, 1)] {
        let prompts = Arc::new(Mutex::new(vec![]));
        let mut session = AgentSession::new(
            Box::new(Script {
                turns: VecDeque::from([call("observe"), text(""), text("Finding")]),
                prompts: prompts.clone(),
            }),
            Box::new(Executor {
                enabled,
                count: Arc::new(AtomicUsize::new(0)),
            }),
            Box::new(Policy(true)),
            rounds,
        )
        .unwrap();
        assert_eq!(
            session.run("Task", &AtomicBool::new(false)).unwrap().text,
            "Finding"
        );
        assert!(!prompts
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.contains("Continue the original user task")));
    }
}
