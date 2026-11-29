//! Terminal admission receipts, independent of host event semantics.
use super::{text, Progress, WorkflowStore, KEY};
use crate::workflow::StepState;
use serde_json::{json, Value};

const RECEIPTS: &str = "event-receipts-v1";
const JOBS: &str = "event-job-definitions-v1";
const SUCCEEDED: &str = "successful-event-references-v1";

fn identity(event: &Value) -> Result<String, String> {
    Ok(json!([text(event, "source", 80)?, text(event, "id", 40)?]).to_string())
}

pub(super) fn receipt(store: &WorkflowStore, event: &Value) -> Result<Option<Value>, String> {
    store
        .archived(RECEIPTS, &identity(event)?)?
        .map(|raw| serde_json::from_str(&raw).map_err(|_| "Invalid archived receipt".into()))
        .transpose()
}

pub(super) fn job(store: &WorkflowStore, id: &str) -> Result<Option<Value>, String> {
    store
        .archived(JOBS, id)?
        .map(|raw| serde_json::from_str(&raw).map_err(|_| "Invalid archived job".into()))
        .transpose()
}

pub(super) fn checkpoint(store: &WorkflowStore, job: &Value) -> Result<Progress, String> {
    let original: Progress =
        serde_json::from_value(job.clone()).map_err(|_| "Invalid admitted job")?;
    original.validate()?;
    let saved = match store.read(&original.id)? {
        Some(raw) => {
            serde_json::from_str::<Progress>(&raw).map_err(|_| "Invalid job checkpoint")?
        }
        None => return Ok(original),
    };
    saved.validate()?;
    if saved.id != original.id
        || saved.version != original.version
        || saved.steps.len() != original.steps.len()
        || saved.steps.iter().zip(&original.steps).any(|(a, b)| {
            a.id != b.id
                || a.executor != b.executor
                || a.input != b.input
                || a.output_bindings != b.output_bindings
                || a.retry != b.retry
        })
    {
        return Err("Checkpoint conflicts with admitted definition".into());
    }
    Ok(saved)
}

pub(super) fn completed(store: &mut WorkflowStore, catalogue: &mut Value) -> Result<usize, String> {
    let mut retained = Vec::new();
    let mut records = Vec::new();
    let mut count = 0;
    for entry in catalogue["events"]
        .as_array()
        .ok_or("Invalid saved events")?
    {
        let jobs = entry["jobs"].as_array().ok_or("Invalid saved jobs")?;
        let mut terminal = !jobs.is_empty();
        let mut successful = false;
        for job in jobs {
            let progress = checkpoint(store, job)?;
            successful |= !progress.cancelled
                && progress
                    .steps
                    .iter()
                    .all(|step| step.state == StepState::Succeeded);
            // Never retire pending work or uncertain effects, even when cancelled.
            terminal &= progress
                .steps
                .iter()
                .all(|step| matches!(step.state, StepState::Succeeded | StepState::Failed));
        }
        if terminal {
            if successful {
                let key = identity(&entry["event"])?;
                records.push((SUCCEEDED.into(), key.clone(), json!(key).to_string()));
            }
            records.push((
                RECEIPTS.into(),
                identity(&entry["event"])?,
                entry.to_string(),
            ));
            for job in jobs {
                records.push((JOBS.into(), text(job, "id", 128)?.into(), job.to_string()));
            }
            count += 1;
        } else {
            retained.push(entry.clone());
        }
    }
    if count != 0 {
        let mut next = catalogue.clone();
        next["events"] = json!(retained);
        // Receipt, original definitions and inbox removal commit together.
        // Execution checkpoints are retained in their existing rows.
        store.archive_and_write(KEY, &next.to_string(), &records)?;
        *catalogue = next;
    }
    Ok(count)
}

pub(super) fn page(store: &WorkflowStore, request: &Value) -> Result<Value, String> {
    let before = request
        .get("before")
        .filter(|v| !v.is_null())
        .map(|v| {
            v.as_i64()
                .filter(|n| *n > 0)
                .ok_or("Invalid archive cursor")
        })
        .transpose()?;
    let limit = request
        .get("limit")
        .map(|v| {
            v.as_u64()
                .filter(|n| (1..=32).contains(n))
                .ok_or("Invalid archive limit")
        })
        .transpose()?
        .unwrap_or(16) as usize;
    let successful = match request.get("successfulOnly") {
        None => false,
        Some(value) => value.as_bool().ok_or("Invalid history filter")?,
    };
    let mut rows = store.archive_page(
        if successful { SUCCEEDED } else { RECEIPTS },
        before,
        limit + 1,
    )?;
    let more = rows.len() > limit;
    rows.truncate(limit);
    let next = if more { rows.last().map(|r| r.0) } else { None };
    let mut events = Vec::new();
    for (_, raw) in rows {
        let raw = if successful {
            let key: String =
                serde_json::from_str(&raw).map_err(|_| "Invalid successful receipt reference")?;
            store
                .archived(RECEIPTS, &key)?
                .ok_or("Missing archived receipt")?
        } else {
            raw
        };
        let mut entry: Value =
            serde_json::from_str(&raw).map_err(|_| "Invalid archived receipt")?;
        for job in entry["jobs"]
            .as_array_mut()
            .ok_or("Invalid archived jobs")?
        {
            *job =
                serde_json::to_value(checkpoint(store, job)?).map_err(|_| "Job encoding failed")?;
        }
        events.push(entry);
    }
    Ok(json!({"status":"succeeded","events":events,"nextBefore":next,"readOnly":true}))
}
