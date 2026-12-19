//! SQLite-backed checkpoint example with simulated actions.
//! Enable the sqlite feature for a dedicated journal file.
use omnix_workflow::*;
use serde_json::json;
use std::sync::atomic::AtomicBool;

struct Host;
impl Executor for Host {
    fn execute(&mut self, _: &str, step: &Step, _: &AtomicBool) -> Outcome {
        println!("Executing demo step: {}", step.id);
        if step.id == "handoff" {
            println!("Simulating lost confirmation; no real device action occurs.");
            Outcome::Interrupted
        } else {
            Outcome::Succeeded(json!({"status":"ok"}))
        }
    }
}
fn main() -> Result<(), String> {
    let path = std::env::args()
        .nth(1)
        .ok_or("Supply an absolute path to a NEW dedicated demo SQLite file")?;
    if !std::path::Path::new(&path).is_absolute() {
        return Err("Use an absolute path".into());
    }
    let mut workflow = Workflow::open(
        SqliteJournal::open(std::path::Path::new(&path))?,
        Progress::new(
            "demo",
            vec![
                Step::new("inspect", "demo", json!({}), RetrySafety::SafeToRepeat),
                Step::new(
                    "handoff",
                    "demo",
                    json!({}),
                    RetrySafety::RequiresReconciliation,
                ),
                Step::new("summarize", "demo", json!({}), RetrySafety::SafeToRepeat),
            ],
        ),
    )?;
    workflow.recover()?;
    if std::env::args().any(|a| a == "--confirm-demo-handoff") {
        workflow.reconcile(
            "handoff",
            Outcome::Succeeded(json!({"demo_confirmation":true})),
        )?;
    }
    loop {
        match workflow.run_next(&mut Host, &AtomicBool::new(false)) {
            Ok(true) => (),
            Ok(false) => break,
            Err(reason) => {
                println!("Blocked: {reason}");
                break;
            }
        }
    }
    println!(
        "{}",
        serde_json::to_string_pretty(workflow.progress()).map_err(|e| e.to_string())?
    );
    Ok(())
}
