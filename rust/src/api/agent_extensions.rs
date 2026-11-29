//! Host-owned tool registration and execution validation.
#[cfg(all(feature = "agent", not(target_arch = "wasm32")))]
#[allow(clippy::type_complexity)]
pub(crate) fn registered_tools<F, Fut>(
    engine_id: Option<u64>,
    registration_json: String,
    execute: F,
) -> Result<
    (
        crate::agent::registry::ToolRegistry,
        Vec<String>,
        String,
        (bool, bool),
        usize,
    ),
    String,
>
where
    F: Fn(String) -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = String> + Send + 'static,
{
    use crate::agent::{intents::EmailIntentTool, registry::*, AgentError, ToolExecutor};
    use crate::core::tools::*;
    use serde_json::{json, Value};
    use std::{
        sync::{
            atomic::{AtomicBool, AtomicU64, Ordering},
            Arc,
        },
        time::Duration,
    };
    struct Host<F> {
        callback: Arc<F>,
        next: Arc<AtomicU64>,
        schema: Value,
        timeout: Duration,
    }
    impl<F, Fut> ToolExecutor for Host<F>
    where
        F: Fn(String) -> Fut + Send + Sync,
        Fut: std::future::Future<Output = String> + Send,
    {
        fn argument_feedback(&self, call: &ToolCall) -> Option<Value> {
            argument_feedback(&self.schema, &call.arguments)
        }
        fn execute(&mut self, call: &ToolCall) -> Result<Value, AgentError> {
            self.execute_cancellable(call, &AtomicBool::new(false))
        }
        fn execute_cancellable(
            &mut self,
            call: &ToolCall,
            cancel: &AtomicBool,
        ) -> Result<Value, AgentError> {
            // Intentionally limited schema dialect: closed objects with scalar fields.
            if cancel.load(Ordering::Acquire) {
                return Err(AgentError::Cancelled);
            }
            if let Some(feedback) = argument_feedback(&self.schema, &call.arguments) {
                return Ok(feedback);
            }
            let id = self.next.fetch_add(1, Ordering::Relaxed).to_string();
            let future = (self.callback)(
                    json!({"requestId":id,"callId":call.id,"toolName":call.name,"arguments":call.arguments})
                        .to_string(),
                );
            wait_for_host(future, &id, cancel, self.timeout)
        }
    }
    if registration_json.len() > 262144 {
        return Err("Registration too large".into());
    }
    let config: Value =
        serde_json::from_str(&registration_json).map_err(|_| "Invalid registration")?;
    let max_rounds = match config.get("maxRounds") {
        None => 4,
        Some(value) => value
            .as_u64()
            .filter(|value| (1..=crate::agent::MAX_AGENT_ROUNDS as u64).contains(value))
            .ok_or("Agent maxRounds must be an integer from 1 to 32")?
            as usize,
    };
    let strings = |key: &str| -> Result<Vec<String>, String> {
        let values = config[key].as_array().ok_or("Missing registration list")?;
        if values.len() > 64 {
            return Err("Registration list too large".into());
        }
        values
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or("Invalid registration name".into())
            })
            .collect()
    };
    let mut grants = strings("grants")?;
    let selected = strings("selectedSkills")?;
    let mut registry = ToolRegistry::default();
    let require_skill_loading = match config.get("requireSkillLoading") {
        None => true,
        Some(value) => value
            .as_bool()
            .ok_or("requireSkillLoading must be a boolean")?,
    };
    registry.set_require_skill_loading(require_skill_loading);
    let require_final_answer = match config.get("requireFinalAnswer") {
        None => false,
        Some(value) => value
            .as_bool()
            .ok_or("requireFinalAnswer must be a boolean")?,
    };
    registry.set_require_final_answer(require_final_answer);
    let continue_after_silent_tool_result = match config.get("continueAfterSilentToolResult") {
        None => false,
        Some(value) => value
            .as_bool()
            .ok_or("continueAfterSilentToolResult must be a boolean")?,
    };
    registry.set_continue_after_silent_tool_result(continue_after_silent_tool_result);
    let prevent_repeated_failures = match config.get("preventRepeatedFailures") {
        None => false,
        Some(value) => value
            .as_bool()
            .ok_or("preventRepeatedFailures must be a boolean")?,
    };
    registry.set_prevent_repeated_failures(prevent_repeated_failures);
    let prepare_for_restore = match config.get("prepareForRestore") {
        None => false,
        Some(value) => value
            .as_bool()
            .ok_or("prepareForRestore must be a boolean")?,
    };
    registry.set_prepare_for_restore(prepare_for_restore);
    let verify_completion = match config.get("verifySkillCompletion") {
        None => false,
        Some(value) => value
            .as_bool()
            .ok_or("verifySkillCompletion must be a boolean")?,
    };
    registry.set_verify_skill_completion(verify_completion);
    let mut catalog = SkillCatalog::default();
    let tools = config["tools"].as_array().ok_or("Missing tools")?;
    if tools.len() > 32 {
        return Err("Too many tools".into());
    }
    let callback = Arc::new(execute);
    let next = Arc::new(AtomicU64::new(1));
    if !config["approvalPolicy"].is_null() {
        use crate::agent::approval::*;
        struct Approver<F> {
            callback: Arc<F>,
            next: Arc<AtomicU64>,
        }
        impl<F, Fut> ToolApprover for Approver<F>
        where
            F: Fn(String) -> Fut + Send + Sync,
            Fut: std::future::Future<Output = String> + Send,
        {
            fn approve(
                &mut self,
                call: &ToolCall,
                cancel: &AtomicBool,
            ) -> Result<bool, AgentError> {
                let id = self.next.fetch_add(1, Ordering::Relaxed).to_string();
                let future = (self.callback)(json!({"requestId":id,"phase":"approval","toolName":call.name,"arguments":call.arguments}).to_string());
                let response = wait_for_host(future, &id, cancel, Duration::from_secs(30))?;
                Ok(response["approved"] == true)
            }
        }
        let policy = &config["approvalPolicy"];
        let mode = match policy["mode"].as_str() {
            Some("reviewEveryCall") => AutonomyMode::ReviewEveryCall,
            Some("scopedAssistance") => AutonomyMode::ScopedAssistance,
            Some("delegatedScope") => AutonomyMode::DelegatedScope,
            _ => return Err("Invalid autonomy mode".into()),
        };
        let names = |key: &str| -> Result<std::collections::BTreeSet<String>, String> {
            let values = policy[key].as_array().ok_or("Missing approval list")?;
            if values.len() > 32 {
                return Err("Approval list too large".into());
            }
            values
                .iter()
                .map(|v| {
                    let name = v.as_str().ok_or("Invalid approval tool")?;
                    if !grants.iter().any(|g| g == name) && name != "load_skill" {
                        return Err("Approval policy cannot grant tools".into());
                    }
                    Ok(name.to_owned())
                })
                .collect()
        };
        let mut guard = ApprovalGuard::new(
            ApprovalPolicy {
                mode,
                automatic_tools: names("automaticTools")?,
                always_review: names("alwaysReview")?,
            },
            Box::new(Approver {
                callback: callback.clone(),
                next: next.clone(),
            }),
        );
        if mode == AutonomyMode::DelegatedScope {
            let calls = policy["maxAutomaticCalls"]
                .as_u64()
                .ok_or("Delegation needs a call budget")?;
            let seconds = policy["validForSeconds"]
                .as_u64()
                .ok_or("Delegation needs an expiry")?;
            guard = guard
                .with_automatic_budget(
                    usize::try_from(calls).map_err(|_| "Invalid budget")?,
                    Duration::from_secs(seconds),
                )
                .map_err(|e| e.to_string())?;
        }
        registry.set_approval(guard);
    }
    for tool in tools {
        let timeout = host_tool_timeout(tool)?;
        let schema = tool["parameters"].clone();
        validate_schema(&schema).map_err(|e| e.to_string())?;
        let name = tool["name"].as_str().ok_or("Missing tool name")?;
        if ["load_skill", "search_knowledge", "prepare_email_intent"].contains(&name) {
            return Err("Reserved adapter name".into());
        }
        registry
            .register(
                ToolDefinition {
                    name: name.into(),
                    description: tool["description"]
                        .as_str()
                        .ok_or("Missing description")?
                        .into(),
                    parameters: schema.clone(),
                },
                Host {
                    callback: callback.clone(),
                    next: next.clone(),
                    schema,
                    timeout,
                },
            )
            .map_err(|e| e.to_string())?;
    }
    let skills = config["skills"].as_array().ok_or("Missing skills")?;
    for skill in skills {
        let field = |key: &str| {
            skill[key]
                .as_str()
                .map(str::to_owned)
                .ok_or("Invalid skill field")
        };
        let required = skill["requiredTools"]
            .as_array()
            .ok_or("Missing skill dependencies")?
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or("Invalid skill dependency")
            })
            .collect::<Result<Vec<_>, _>>()?;
        catalog
            .register(Skill {
                name: field("name")?,
                description: field("description")?,
                instructions: field("instructions")?,
                required_tools: required,
            })
            .map_err(|e| e.to_string())?;
    }
    let catalog = catalog
        .select(&selected, &grants)
        .map_err(|e| e.to_string())?;
    let discovery = catalog.discovery();
    if !selected.is_empty() {
        registry
            .register_skills(catalog)
            .map_err(|e| e.to_string())?;
        grants.push("load_skill".into());
    }
    if grants.iter().any(|n| n == "search_knowledge") {
        let engine = super::interaction::native::engine(
            engine_id.ok_or("Knowledge tool requires a live Omnix engine")?,
        )?;
        engine
            .register_knowledge_tool(&mut registry)
            .map_err(|e| e.to_string())?;
    }
    if grants.iter().any(|n| n == "prepare_email_intent") {
        registry
            .register(EmailIntentTool::definition(), EmailIntentTool)
            .map_err(|e| e.to_string())?;
    }
    Ok((
        registry,
        grants,
        discovery,
        (
            config["images"].as_bool().unwrap_or(false),
            config["audio"].as_bool().unwrap_or(false),
        ),
        max_rounds,
    ))
}

#[cfg(all(feature = "agent", not(target_arch = "wasm32")))]
fn wait_for_host(
    future: impl std::future::Future<Output = String>,
    id: &str,
    cancel: &std::sync::atomic::AtomicBool,
    timeout: std::time::Duration,
) -> Result<serde_json::Value, crate::agent::AgentError> {
    use crate::agent::AgentError;
    use std::{
        sync::atomic::Ordering,
        task::{Context, Waker},
        time::Instant,
    };
    let mut future = Box::pin(future);
    let deadline = Instant::now() + timeout;
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(AgentError::Cancelled);
        }
        if Instant::now() >= deadline {
            // A timed-out callback may still be running in the host. Return
            // uncertainty as evidence, not an opaque fatal agent error.
            return Ok(serde_json::json!({
                "status":"interrupted",
                "reason":"Host tool timed out. Execution outcome is unconfirmed; the handler may still be running. Do not repeat this action automatically. Check its outcome before retrying."
            }));
        }
        if let std::task::Poll::Ready(raw) = future.as_mut().poll(&mut context) {
            if raw.len() > 65536 {
                return Err(AgentError::Limit);
            }
            let response: serde_json::Value =
                serde_json::from_str(&raw).map_err(|_| AgentError::Execution)?;
            if response["requestId"] != id || response.get("result").is_none() {
                return Err(AgentError::Execution);
            }
            return Ok(response["result"].clone());
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[cfg(all(feature = "agent", not(target_arch = "wasm32")))]
fn host_tool_timeout(tool: &serde_json::Value) -> Result<std::time::Duration, String> {
    let seconds = match tool.get("timeoutSeconds") {
        None => 30,
        Some(value) => value
            .as_u64()
            .filter(|v| (1..=300).contains(v))
            .ok_or("Host tool timeoutSeconds must be an integer from 1 to 300")?,
    };
    Ok(std::time::Duration::from_secs(seconds))
}

#[cfg(all(feature = "agent", not(target_arch = "wasm32")))]
fn validate_schema(schema: &serde_json::Value) -> Result<(), crate::agent::AgentError> {
    use crate::agent::AgentError;
    if schema["type"] != "object" || schema["additionalProperties"] != false {
        return Err(AgentError::InvalidArguments);
    }
    let properties = schema["properties"]
        .as_object()
        .ok_or(AgentError::InvalidArguments)?;
    let required = schema["required"]
        .as_array()
        .ok_or(AgentError::InvalidArguments)?;
    if properties.len() > 16
        || schema.as_object().is_none_or(|o| o.len() != 4)
        || required
            .iter()
            .any(|v| v.as_str().is_none_or(|name| !properties.contains_key(name)))
        || properties.values().any(|p| {
            p.as_object().is_none_or(|o| {
                o.keys()
                    .any(|key| key != "type" && key != "description" && key != "enum")
                    || !crate::tool_arguments::valid_scalar_enum(p)
                    || o.get("description").is_some_and(|description| {
                        description
                            .as_str()
                            .is_none_or(|s| s.len() > 4096 || s.contains('\0'))
                    })
            }) || !["string", "boolean", "integer", "number"]
                .iter()
                .any(|t| p["type"] == *t)
        })
    {
        return Err(AgentError::InvalidArguments);
    }
    Ok(())
}
#[cfg(all(feature = "agent", not(target_arch = "wasm32")))]
fn validate_arguments(
    schema: &serde_json::Value,
    args: &serde_json::Value,
) -> Result<(), crate::agent::AgentError> {
    crate::tool_arguments::validate(schema, args, &Default::default())
        .map_err(|_| crate::agent::AgentError::InvalidArguments)
}

#[cfg(all(feature = "agent", not(target_arch = "wasm32")))]
fn argument_feedback(
    schema: &serde_json::Value,
    args: &serde_json::Value,
) -> Option<serde_json::Value> {
    validate_arguments(schema, args).err()?;
    let mut issues = Vec::new();
    if let Some(args) = args.as_object() {
        if args.len() > 16 {
            issues.push("Too many fields (maximum 16)".to_owned());
        }
        if let Some(required) = schema["required"].as_array() {
            for name in required.iter().filter_map(|v| v.as_str()) {
                if !args.contains_key(name) {
                    issues.push(format!("Missing required field: {name}"));
                }
            }
        }
        if let Some(properties) = schema["properties"].as_object() {
            // Never echo unknown keys or supplied values: either can contain private text.
            if args.keys().any(|name| !properties.contains_key(name)) {
                issues.push("Unexpected field(s); use only declared fields".to_owned());
            }
            for (name, property) in properties {
                let Some(value) = args.get(name) else {
                    continue;
                };
                let expected = property["type"].as_str().unwrap_or("unsupported");
                let valid = match expected {
                    "string" => value.is_string(),
                    "boolean" => value.is_boolean(),
                    "integer" => value.is_i64() || value.is_u64(),
                    "number" => value.is_number(),
                    _ => false,
                };
                if !valid {
                    issues.push(format!("Field {name} must be {expected}"));
                } else if property["enum"]
                    .as_array()
                    .is_some_and(|values| !values.contains(value))
                {
                    issues.push(format!(
                        "Field {name} must be one of its declared enum values"
                    ));
                } else if value
                    .as_str()
                    .is_some_and(|s| s.len() > 8192 || s.contains('\0'))
                {
                    issues.push(format!(
                        "Field {name} exceeds string limits or contains NUL"
                    ));
                }
            }
        }
    } else {
        issues.push("Arguments must be an object".to_owned());
    }
    let reason = format!("{}. No host action was executed.", issues.join("; "));
    #[cfg(debug_assertions)]
    eprintln!("[Omnix][tool-schema] {reason}");
    Some(serde_json::json!({
        "status": "invalid_arguments",
        "reason": reason,
        "issues": issues,
        "expectedSchema": schema,
    }))
}

#[cfg(all(test, feature = "agent", not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    #[test]
    fn host_futures_preserve_correlation_and_reject_malformed_responses() {
        use std::{sync::atomic::AtomicBool, time::Duration};
        let cancel = AtomicBool::new(false);
        let result = wait_for_host(
            std::future::ready(
                r#"{"requestId":"7","result":{"status":"succeeded","text":"Écran 🦀"}}"#.to_owned(),
            ),
            "7",
            &cancel,
            Duration::from_secs(1),
        )
        .unwrap();
        assert_eq!(result["text"], "Écran 🦀");
        for response in [
            r#"{"requestId":"8","result":{}}"#,
            r#"{"requestId":"7"}"#,
            "invalid",
        ] {
            assert!(wait_for_host(
                std::future::ready(response.to_owned()),
                "7",
                &cancel,
                Duration::from_secs(1)
            )
            .is_err());
        }
        assert!(wait_for_host(
            std::future::ready("x".repeat(65537)),
            "7",
            &cancel,
            Duration::from_secs(1)
        )
        .is_err());
    }

    #[test]
    fn pending_host_futures_cancel_and_timeout_without_confirming_execution() {
        use std::{
            sync::atomic::{AtomicBool, Ordering},
            time::Duration,
        };
        let cancel = AtomicBool::new(false);
        let result = wait_for_host(
            std::future::pending(),
            "7",
            &cancel,
            Duration::from_millis(1),
        )
        .unwrap();
        assert_eq!(result["status"], "interrupted");
        assert!(result["reason"].as_str().unwrap().contains("unconfirmed"));
        cancel.store(true, Ordering::Release);
        assert!(matches!(
            wait_for_host(std::future::pending(), "7", &cancel, Duration::from_secs(1)),
            Err(crate::agent::AgentError::Cancelled)
        ));
    }
    #[test]
    fn restoration_preparation_configuration_is_optional_and_boolean() {
        for flag in [
            None,
            Some(serde_json::json!(false)),
            Some(serde_json::json!(true)),
            Some(serde_json::json!("true")),
            Some(serde_json::json!(null)),
        ] {
            let mut registration =
                serde_json::json!({"tools":[],"skills":[],"selectedSkills":[],"grants":[]});
            if let Some(value) = &flag {
                registration["prepareForRestore"] = value.clone();
            }
            let result = registered_tools(None, registration.to_string(), |_| {
                Box::pin(async { "{}".into() })
            });
            assert_eq!(
                result.is_ok(),
                flag.as_ref().is_none_or(serde_json::Value::is_boolean)
            );
        }
    }
    #[test]
    fn final_answer_configuration_is_optional_and_boolean() {
        for flag in [
            None,
            Some(serde_json::json!(false)),
            Some(serde_json::json!(true)),
            Some(serde_json::json!("true")),
            Some(serde_json::json!(null)),
        ] {
            let mut registration =
                serde_json::json!({"tools":[],"skills":[],"selectedSkills":[],"grants":[]});
            if let Some(value) = &flag {
                registration["requireFinalAnswer"] = value.clone();
            }
            let result = registered_tools(None, registration.to_string(), |_| {
                Box::pin(async { "{}".into() })
            });
            assert_eq!(
                result.is_ok(),
                flag.as_ref().is_none_or(serde_json::Value::is_boolean)
            );
        }
    }
    #[test]
    fn completion_review_configuration_is_explicit_and_boolean() {
        for flag in [
            None,
            Some(serde_json::json!(false)),
            Some(serde_json::json!(true)),
            Some(serde_json::json!("true")),
            Some(serde_json::json!(null)),
        ] {
            let mut registration =
                serde_json::json!({"tools":[],"skills":[],"selectedSkills":[],"grants":[]});
            if let Some(value) = &flag {
                registration["verifySkillCompletion"] = value.clone();
            }
            let result = registered_tools(None, registration.to_string(), |_| {
                Box::pin(std::future::ready(String::new()))
            });
            assert_eq!(
                result.is_ok(),
                flag.as_ref().is_none_or(|value| value.is_boolean())
            );
        }
    }
    #[test]
    fn registered_round_budget_is_bounded_and_old_configs_keep_four() {
        let base = serde_json::json!({"tools":[],"skills":[],"selectedSkills":[],"grants":[]});
        let parse = |value: serde_json::Value| {
            registered_tools(None, value.to_string(), |_| {
                Box::pin(std::future::ready(String::new()))
            })
        };
        assert_eq!(parse(base.clone()).unwrap().4, 4);
        for required in [true, false] {
            let mut value = base.clone();
            value["requireSkillLoading"] = serde_json::json!(required);
            assert!(parse(value).is_ok());
        }
        let mut invalid_policy = base.clone();
        invalid_policy["requireSkillLoading"] = serde_json::json!("false");
        assert!(parse(invalid_policy).is_err());
        for rounds in [1, 4, 10, 32] {
            let mut value = base.clone();
            value["maxRounds"] = serde_json::json!(rounds);
            assert_eq!(parse(value).unwrap().4, rounds);
        }
        for invalid in [
            serde_json::json!(0),
            serde_json::json!(-1),
            serde_json::json!(33),
            serde_json::json!(4.5),
            serde_json::json!("10"),
            serde_json::json!(null),
        ] {
            let mut value = base.clone();
            value["maxRounds"] = invalid;
            assert!(parse(value).is_err());
        }
    }
    #[test]
    #[ignore = "Requires OMNIX_TEST_HOST_REGISTRATION from a host consumer contract test"]
    fn external_host_catalog_registers() {
        let raw = std::env::var("OMNIX_TEST_HOST_REGISTRATION")
            .expect("Supply the host-generated registration JSON");
        let supplied: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let expected = supplied["tools"]
            .as_array()
            .expect("Host tools array")
            .len();
        assert!(
            expected > 0,
            "A contract test must supply actual tool schemas"
        );
        let (registry, grants, _, _, _) =
            registered_tools(None, raw, |_| Box::pin(std::future::ready(String::new())))
                .expect("Host-generated definitions must pass native registration");
        assert_eq!(registry.definitions().len(), expected);
        assert_eq!(grants.len(), expected);
    }

    #[test]
    fn scalar_enums_are_registered_and_invalid_values_receive_repair_feedback() {
        let schema = serde_json::json!({"type":"object","properties":{
            "hour":{"type":"integer","enum":(0..24).collect::<Vec<_>>()}
        },"required":["hour"],"additionalProperties":false});
        assert!(validate_schema(&schema).is_ok());
        assert!(argument_feedback(&schema, &serde_json::json!({"hour":15})).is_none());
        let feedback = argument_feedback(&schema, &serde_json::json!({"hour":1500})).unwrap();
        assert_eq!(feedback["status"], "invalid_arguments");
        assert!(feedback["reason"].as_str().unwrap().contains("enum"));
        assert!(!feedback["reason"].as_str().unwrap().contains("1500"));
        let mut invalid = schema;
        invalid["properties"]["hour"]["enum"] = serde_json::json!(["15"]);
        assert!(validate_schema(&invalid).is_err());
    }
    #[test]
    fn parameter_descriptions_are_metadata_not_extra_arguments() {
        let schema = serde_json::json!({"type":"object","properties":{
            "sender":{"type":"string","description":"Exact host identifier"},
            "instructions":{"type":"string","description":"Task instructions"}
        },"required":["sender","instructions"],"additionalProperties":false});
        assert!(validate_schema(&schema).is_ok());
        let registration = serde_json::json!({
            "tools":[{"name":"host_create_message_task","description":"Consumer test tool","parameters":schema}],
            "skills":[],"selectedSkills":[],"grants":["host_create_message_task"]
        });
        let (registry, _, _, _, _) = registered_tools(None, registration.to_string(), |_| {
            Box::pin(std::future::ready(String::new()))
        })
        .expect("Described parameters must pass real agent registration");
        assert_eq!(registry.definitions().len(), 1);
        assert!(validate_arguments(
            &schema,
            &serde_json::json!({"sender":"Alice","instructions":"Test"})
        )
        .is_ok());
        assert!(validate_arguments(&schema, &serde_json::json!({"sender":"Alice","instructions":"Test","description":"not an argument"})).is_err());
        let mut invalid = schema.clone();
        invalid["properties"]["sender"]["description"] = serde_json::json!(42);
        assert!(validate_schema(&invalid).is_err());
        invalid = schema;
        invalid["properties"]["sender"]["unsupported"] = serde_json::json!(true);
        assert!(validate_schema(&invalid).is_err());
    }
    #[test]
    fn host_wait_is_bounded_cancelled_and_correlated() {
        use std::{
            future::{pending, ready},
            sync::atomic::AtomicBool,
            time::Duration,
        };
        let running = AtomicBool::new(false);
        let second = Duration::from_secs(1);
        assert_eq!(
            wait_for_host(
                ready(r#"{"requestId":"1","result":{"utc":"now"}}"#.into()),
                "1",
                &running,
                second
            )
            .unwrap()["utc"],
            "now"
        );
        assert!(wait_for_host(
            ready(r#"{"requestId":"stale","result":{}}"#.into()),
            "1",
            &running,
            second
        )
        .is_err());
        assert!(matches!(
            wait_for_host(pending(), "1", &AtomicBool::new(true), second),
            Err(crate::agent::AgentError::Cancelled)
        ));
        let timed_out = wait_for_host(pending(), "1", &running, Duration::ZERO).unwrap();
        assert_eq!(timed_out["status"], "interrupted");
        assert!(timed_out["reason"]
            .as_str()
            .unwrap()
            .contains("Do not repeat"));
        assert!(wait_for_host(ready("x".repeat(65537)), "1", &running, second).is_err());
    }
    #[test]
    fn host_timeout_configuration_is_optional_and_bounded() {
        use serde_json::json;
        assert_eq!(host_tool_timeout(&json!({})).unwrap().as_secs(), 30);
        assert_eq!(
            host_tool_timeout(&json!({"timeoutSeconds":120}))
                .unwrap()
                .as_secs(),
            120
        );
        for value in [
            json!(0),
            json!(301),
            json!(-1),
            json!(1.5),
            json!("120"),
            json!(null),
        ] {
            assert!(host_tool_timeout(&json!({"timeoutSeconds":value})).is_err());
        }
    }
    #[test]
    fn host_arguments_use_a_closed_supported_schema() {
        let schema = serde_json::json!({"type":"object","properties":{"zone":{"type":"string"}},"required":["zone"],"additionalProperties":false});
        assert!(validate_schema(&schema).is_ok());
        assert!(validate_arguments(&schema, &serde_json::json!({"zone":"UTC"})).is_ok());
        for args in [
            serde_json::json!({}),
            serde_json::json!({"zone":1}),
            serde_json::json!({"zone":"UTC","command":"shell"}),
        ] {
            assert!(validate_arguments(&schema, &args).is_err());
        }
        assert!(validate_schema(&serde_json::json!({"type":"object"})).is_err());
    }

    #[test]
    fn invalid_host_arguments_provide_repair_feedback_without_echoing_input() {
        let schema = serde_json::json!({"type":"object","properties":{"title":{"type":"string"},"location":{"type":"string"}},"required":["title","location"],"additionalProperties":false});
        let feedback =
            argument_feedback(&schema, &serde_json::json!({"title":"private title"})).unwrap();
        assert_eq!(feedback["status"], "invalid_arguments");
        assert_eq!(feedback["expectedSchema"], schema);
        assert!(!feedback.to_string().contains("private title"));
        assert!(feedback["reason"]
            .as_str()
            .unwrap()
            .contains("Missing required field: location"));
        assert!(argument_feedback(
            &schema,
            &serde_json::json!({"title":"meeting","location":""})
        )
        .is_none());
    }

    #[test]
    fn feedback_identifies_types_without_echoing_unknown_keys_or_values() {
        let schema = serde_json::json!({"type":"object","properties":{"title":{"type":"string"}},"required":["title"],"additionalProperties":false});
        let feedback = argument_feedback(
            &schema,
            &serde_json::json!({"title":42,"private appointment":"secret"}),
        )
        .unwrap();
        let text = feedback.to_string();
        assert!(text.contains("Field title must be string"));
        assert!(text.contains("Unexpected field"));
        assert!(!text.contains("private appointment"));
        assert!(!text.contains("secret"));
        assert!(!text.contains("42"));
    }
}
