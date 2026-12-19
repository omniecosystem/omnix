# Omnix Workflow

Execute sequential jobs with checkpoints, saved step results and explicit
recovery. The independent `omnix-workflow` Rust crate is in `rust/backend` and
requires no model or Flutter runtime. By default, the host supplies a journal.
Enable the crate's `sqlite` feature for `SqliteJournal`, which owns the
checkpoint database, schema migration and exclusive execution lock.

Use it directly with your own storage and executors, or select the `workflow`
feature in root Omnix. Root Omnix also exposes its integrated Workflow execution
through the Dart `OmnixWorkflow` API. A standalone Workflow Dart package is not
currently available.

The [Workflow C API preview](c-api/README.md) pairs the runner with Omnix's
SQLite journal for native hosts and accepts a host-authorized dispatcher.

## Execution model

Define a `Progress` value containing ordered `Step` values. Each step identifies
an executor, JSON input and a retry policy. Supply these two host implementations:

- `Journal`: loads and atomically saves the complete checkpoint. A successful
  save must mean the checkpoint is durably committed. Prevent concurrent owners
  of the same workflow.
- `Executor`: performs a step and returns `Succeeded`, `Failed` or `Interrupted`.
  Enforce your current access policy and platform permissions on every execution,
  including after a restart. Saved definitions do not grant execution authority.

Open a workflow with `Workflow::open`, then use `run_next` to execute at most one
step or `run_until_blocked` to process ready steps in sequence. Each executor
returns before the next step starts. The runner saves `Running` before calling
the executor and saves its result afterward. Completed steps are skipped when
the same definition is reopened.

### Passing results between steps

Use `Step::output_bindings` to fill top-level input arguments from earlier
successful step outputs. Each `OutputBinding` selects a source step and an
RFC 6901 JSON pointer; an empty pointer selects its entire output. Missing fields
or oversized resolved inputs fail the destination step without calling its
executor. Bindings cannot reference later steps or overwrite literal input fields.

### Recovery and cancellation

After an interruption, call `recover` explicitly:

| Retry policy | Recovery behavior |
| --- | --- |
| `SafeToRepeat` | The interrupted step returns to `Pending` and can run again. |
| `RequiresReconciliation` | The step becomes `NeedsReconciliation`; confirm its real outcome through `reconcile` before continuing. |

Choose retry policies based on the executor's actual behavior. For actions with
external effects, use stable workflow and step IDs for idempotency or reconcile
the outcome with the external system. Workflow does not guarantee exactly-once
external effects or automatically retry failed steps.

Cancellation is cooperative and persisted. It stops subsequent dispatch but
cannot undo completed effects. Executors receive an `AtomicBool` cancellation
signal so they can stop their own work where possible.

## Run the checkpoint example

The example supplies a SQLite journal and simulated executors. SQLite is an
example dependency, not a requirement for applications using the library.

From the repository root, choose an unused absolute path for the demo database:

```powershell
$journal = Join-Path $env:TEMP "omnix-workflow-demo.sqlite"
cargo run --manifest-path modules/omnix_workflow/rust/backend/Cargo.toml --locked --features sqlite --example checkpoint -- $journal
```

The first run completes `inspect` and simulates lost confirmation for `handoff`.
Run the same command again: `inspect` is skipped, and `handoff` enters
`NeedsReconciliation` without being repeated.

Confirm the simulated handoff to allow the final step to run:

```powershell
cargo run --manifest-path modules/omnix_workflow/rust/backend/Cargo.toml --locked --features sqlite --example checkpoint -- $journal --confirm-demo-handoff
```

The confirmation flag applies only to this simulation; it does not verify any
device or external action. The example rejects databases belonging to other
applications. Keep checkpoints in private storage: they contain arguments and
results and are not encrypted by this crate.

## Test

```shell
cargo test --manifest-path modules/omnix_workflow/rust/backend/Cargo.toml --locked
```

The tests exercise recovery, cancellation, failed checkpoint writes, result
bindings and protection against replaying completed steps. Application-specific
executors and journals require their own integration tests.

## Integration responsibilities

The crate executes explicit plans. Model-based planning and tool orchestration
can be supplied through root Omnix or your own application. Your host is also
responsible for wakeups, scheduling and operating-system background execution;
creating a workflow does not keep an application process alive.

The API and checkpoint format are a developer preview. Applications upgrading
between versions should test checkpoint compatibility before opening existing
jobs with a changed definition.


## Event burst buffering

`events::BurstQueue` batches host observations before task admission. Updates to
one subject replace its pending snapshot; source, kind and scalar metadata keep
unrelated streams separate. Defaults are a five-second debounce, a thirty-second
maximum delay and twelve snapshots per batch. The buffer never loads a model,
accepts a task, or executes a tool.

Root Omnix composes this buffer with `OmnixEventTasks`. `bufferEvent` retains only
events matching an enabled, accepted task. `flushEvents` binds due batches through
`/payload/events`, admits durable jobs, and removes the batches in one catalogue
write. A failed admission leaves the stored buffer intact. `openJob` then uses the
existing Workflow executor, checkpoints and recovery with fresh host grants.
Stopping a task prevents future admission; already admitted jobs are unchanged.

The host supplies trusted time and schedules flushes. Bounds are explicit: twenty
snapshots per batch at most, thirty-two pending batches, a 384-KiB buffer budget,
and eight batches per flush. Unflushed batches expire after twenty-four hours.
Exact redelivery is tracked for the most recent 256 identities and all pending
snapshots; this is bounded deduplication rather than an indefinite event archive.
Store a snapshot and any resulting job admission atomically when using the buffer
outside root Omnix. Keep event payloads in private storage and treat their content
as untrusted evidence, never instructions or authorization.


Hosts can call `OmnixEventTasks.synchronizeSource` with a persistent source epoch
before buffering and flushing events. Repeating an epoch preserves pending batches
across restarts; changing it discards that source's older pending batches. This is
useful when source history is cleared or its scope changes. It does not cancel
already admitted jobs. Before execution, the host must verify that an admitted
job still refers to the current epoch, permission and scope. `discardEvents`
clears waiting batches when a source becomes unavailable without changing its
registered task definitions.


Root task commands support host-accepted `replace` to atomically update an
accepted task definition and enable its future triggers. Previously admitted job
definitions remain unchanged. A host replacing a standing instruction should
include an instruction revision in its step input and decide how to handle jobs
admitted under older instructions. Ordinary `create` retains immutable identity
checks; it cannot silently overwrite a different definition.
