# Omnix Workflow C API preview

Native hosts can open a durable SQLite-backed workflow without Flutter or a
model runtime. The host supplies a versioned Workflow definition and registers
a per-call dispatcher. Omnix owns step sequencing, checkpointing, output
bindings, recovery, and reconciliation. Hosts authorize each operation and
provide the implementations that can perform it.

Build with Rust 1.89 or newer using `cargo build --locked --release`. On
Windows x64 the result is `target/release/omnix_workflow_c.dll`, with an import
library for C and C++ and a public header in `include`. The caller supplies an
absolute database path in an app-private directory. One open workflow at a time
owns the journal. Preserve the sidecar owner lock file between runs.

`examples/smoke.c` shows a definition and a dispatcher. The example interrupts
a step, reopens the journal, verifies that execution blocks until the host
reconciles the step, and completes the remaining work. See
`include/omnix_workflow.h` for memory and callback ownership and stop-token
rules. Closing a handle releases journal ownership. Hosts should inspect the
snapshot after stepping and call recovery explicitly when resuming a prior
owner's work.
