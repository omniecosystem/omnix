package xyz.omniecosystem.omnix

import java.util.concurrent.CompletableFuture

/**
 * A durable Rust workflow. Run blocking calls on a worker thread.
 * Keep any supplied runtime alive until the workflow has closed.
 */
class OmnixWorkflow private constructor(private var handle: Long) : AutoCloseable {
    companion object {
        fun isAvailable(): Boolean = NativeBindings.workflowAvailable()

        fun taskCommand(databasePath: String, commandJson: String): String =
            NativeBindings.taskCommand(databasePath, commandJson)

        fun open(
            databasePath: String,
            definitionJson: String,
            registrationJson: String,
            engine: OmnixRuntime? = null,
            tools: (String) -> CompletableFuture<String>,
        ): OmnixWorkflow = OmnixWorkflow(NativeBindings.workflowOpen(
            databasePath, definitionJson, registrationJson, engine?.sharedHandle() ?: 0,
            NativeToolCallback(tools),
        ))

        fun openJob(
            databasePath: String,
            jobId: String,
            registrationJson: String,
            engine: OmnixRuntime? = null,
            tools: (String) -> CompletableFuture<String>,
        ): OmnixWorkflow = OmnixWorkflow(NativeBindings.workflowOpenJob(
            databasePath, jobId, registrationJson, engine?.sharedHandle() ?: 0,
            NativeToolCallback(tools),
        ))
    }

    private fun activeHandle(): Long = synchronized(this) {
        check(handle != 0L) { "Workflow is closed" }
        handle
    }

    fun runNext(): String = NativeBindings.workflowRunNext(activeHandle())
    fun runUntilBlocked(): String = NativeBindings.workflowRunUntilBlocked(activeHandle())
    fun progress(): String = NativeBindings.workflowProgress(activeHandle())
    fun recover(): String = NativeBindings.workflowRecover(activeHandle())
    fun reconcile(stepId: String, succeeded: Boolean, evidence: String): String =
        NativeBindings.workflowReconcile(activeHandle(), stepId, succeeded, evidence)

    @Synchronized
    fun cancel() {
        if (handle != 0L) NativeBindings.workflowCancel(handle)
    }

    /** Call after execution drains. A busy native workflow keeps its handle for retry. */
    @Synchronized
    override fun close() {
        if (handle == 0L) return
        NativeBindings.workflowClose(handle)
        handle = 0
    }
}
