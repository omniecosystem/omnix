use super::task_command;
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::Duration;

struct ReleaseWorkers(Arc<(Mutex<bool>, Condvar)>);
impl Drop for ReleaseWorkers {
    fn drop(&mut self) {
        *self.0 .0.lock().unwrap() = true;
        self.0 .1.notify_all();
    }
}

#[test]
fn history_reads_complete_while_all_synchronous_bridge_workers_are_busy() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("history.sqlite");
    let path = database.to_string_lossy().into_owned();
    engine::task_runtime::command(&database, r#"{"operation":"list"}"#).unwrap();
    let pool = &crate::frb_generated::FLUTTER_RUST_BRIDGE_HANDLER
        .thread_pool()
        .0;
    let release = ReleaseWorkers(Arc::new((Mutex::new(false), Condvar::new())));
    let (started, ready) = mpsc::channel();
    for _ in 0..pool.max_count() {
        let started = started.clone();
        let gate = release.0.clone();
        pool.execute(move || {
            started.send(()).unwrap();
            let (lock, wake) = &*gate;
            let mut released = lock.lock().unwrap();
            while !*released {
                released = wake.wait(released).unwrap();
            }
        });
    }
    for _ in 0..pool.max_count() {
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    let (finished, result) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let answer = runtime.block_on(task_command(
            path,
            r#"{"operation":"history","successfulOnly":true}"#.into(),
        ));
        finished.send(answer).unwrap();
    });
    let answer = result.recv_timeout(Duration::from_secs(5));
    drop(release);
    reader.join().unwrap();
    let answer: serde_json::Value = serde_json::from_str(
        &answer
            .expect("History waited for the synchronous bridge pool")
            .unwrap(),
    )
    .unwrap();
    assert_eq!(answer["status"], "succeeded");
    assert_eq!(answer["events"], serde_json::json!([]));
}
