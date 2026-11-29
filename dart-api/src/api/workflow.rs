//! Flutter adapter for the shared native workflow owner.
use engine::workflow_hosting;
use flutter_rust_bridge::DartFnFuture;

pub fn workflow_open(
    database_path: String,
    definition_json: String,
    registration_json: String,
    engine_id: Option<u64>,
    execute: impl Fn(String) -> DartFnFuture<String> + Send + Sync + 'static,
) -> Result<u64, String> {
    workflow_hosting::open(
        database_path,
        definition_json,
        registration_json,
        engine_id,
        execute,
    )
}

pub fn workflow_run_next(workflow_id: u64) -> Result<String, String> {
    workflow_hosting::workflow_run_next(workflow_id)
}

pub fn workflow_run_until_blocked(workflow_id: u64) -> Result<String, String> {
    workflow_hosting::workflow_run_until_blocked(workflow_id)
}

pub fn workflow_progress(workflow_id: u64) -> Result<String, String> {
    workflow_hosting::workflow_progress(workflow_id)
}

pub fn workflow_recover(workflow_id: u64) -> Result<String, String> {
    workflow_hosting::workflow_recover(workflow_id)
}

pub fn workflow_reconcile(
    workflow_id: u64,
    step_id: String,
    succeeded: bool,
    evidence_json: String,
) -> Result<String, String> {
    workflow_hosting::workflow_reconcile(workflow_id, step_id, succeeded, evidence_json)
}

#[flutter_rust_bridge::frb(sync)]
pub fn workflow_cancel(workflow_id: u64) -> Result<(), String> {
    workflow_hosting::workflow_cancel(workflow_id)
}

pub fn workflow_close(workflow_id: u64) -> Result<(), String> {
    workflow_hosting::workflow_close(workflow_id)
}
