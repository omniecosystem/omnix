//! Bridge only: task admission and persistence live in root Rust.
/// Applies a host-supplied catalogue command; no tools or OS schedulers run here.
pub async fn task_command(database_path: String, command_json: String) -> Result<String, String> {
    #[cfg(all(feature = "workflow-local", not(target_arch = "wasm32")))]
    {
        let history = command_json.len() <= 65536
            && serde_json::from_str::<serde_json::Value>(&command_json)
                .is_ok_and(|request| request["operation"] == "history");
        let elapsed = std::time::Instant::now();
        if history {
            log::info!("[Omnix][task-history] stage=dispatch");
        }
        // Keep storage off the bridge pool shared with long synchronous engines.
        tokio::task::spawn_blocking(move || {
            if history {
                log::info!(
                    "[Omnix][task-history] stage=worker-start elapsedMs={}",
                    elapsed.elapsed().as_millis()
                );
            }
            let result = engine::workflow_hosting::task_command(database_path, command_json);
            if history {
                log::info!(
                    "[Omnix][task-history] stage=finished success={} elapsedMs={}",
                    result.is_ok(),
                    elapsed.elapsed().as_millis()
                );
            }
            result
        })
        .await
        .map_err(|_| "Workflow storage worker failed".to_string())?
    }
    #[cfg(not(all(feature = "workflow-local", not(target_arch = "wasm32"))))]
    {
        let _ = (database_path, command_json);
        Err("Native local Workflow is not selected".into())
    }
}

#[cfg(all(test, feature = "workflow-local", not(target_arch = "wasm32")))]
#[path = "tasks_tests.rs"]
mod tests;
