//! Optional suppression of unchanged calls after consecutive reported failures.
//! Evidence is scoped to one user turn; successful observations break the streak.
use super::*;

pub(super) fn feedback(call: &ToolCall, evidence: &[(ToolCall, Value)]) -> Option<Value> {
    let failures = evidence
        .iter()
        .rev()
        .take_while(|(previous, value)| {
            previous.name == call.name
                && previous.arguments == call.arguments
                && matches!(
                    value["status"].as_str(),
                    Some("failed" | "unavailable" | "repeat_blocked")
                )
        })
        .take(2)
        .count();
    (failures == 2).then(|| json!({
        "status": "repeat_blocked",
        "reason": "No action was executed. This unchanged call already failed twice without intervening progress. Use fresh observations or different arguments, or explain the blocker. Do not repeat this call or claim success."
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn call(id: &str, value: &str) -> ToolCall {
        ToolCall {
            id: id.into(),
            name: "tool".into(),
            arguments: json!({"value": value}),
        }
    }
    #[test]
    fn blocks_only_unchanged_consecutive_failures_ignoring_correlation_ids() {
        let failed = json!({"status":"failed"});
        let mut evidence = vec![(call("1", "a"), failed.clone())];
        assert!(feedback(&call("2", "a"), &evidence).is_none());
        evidence.push((call("2", "a"), failed));
        assert_eq!(
            feedback(&call("3", "a"), &evidence).unwrap()["status"],
            "repeat_blocked"
        );
        assert!(feedback(&call("3", "b"), &evidence).is_none());
        evidence.push((call("4", "a"), json!({"status":"succeeded"})));
        assert!(feedback(&call("5", "a"), &evidence).is_none());
    }
    #[test]
    fn uncertain_or_unclassified_results_are_not_assumed_failed() {
        for value in [json!({"status":"uncertain"}), json!({"text":"unknown"})] {
            assert!(feedback(
                &call("3", "a"),
                &[(call("1", "a"), value.clone()), (call("2", "a"), value)]
            )
            .is_none());
        }
    }
}
