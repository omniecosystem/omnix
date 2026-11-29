package xyz.omniecosystem.omnix

internal fun interface NativeEventCallback {
    fun onEvent(kind: String, text: String?): Boolean
}
internal fun interface NativeAgentEventCallback { fun onAgentEvent(event: String): Boolean }
internal fun interface NativeToolCallback { fun onTool(request: String): java.util.concurrent.CompletableFuture<String> }

internal object NativeBindings {
    init {
        val explicitLibrary = System.getProperty("omnix.native.library")
        if (explicitLibrary != null) {
            System.load(explicitLibrary)
        } else {
            try {
                System.loadLibrary("omnix_kotlin")
            } catch (_: UnsatisfiedLinkError) {
                try {
                    System.loadLibrary("omnix_dart")
                } catch (_: UnsatisfiedLinkError) {
                    System.loadLibrary("omnix_system")
                }
            }
        }
        check(abiVersion() == 1) { "Unsupported Omnix native host ABI" }
    }
    @JvmStatic external fun abiVersion(): Int
    @JvmStatic external fun capabilities(): Int
    @JvmStatic external fun nexusIdentity(directory: String, create: Boolean): String
    @JvmStatic external fun nexusPair(directory: String, origin: String, invite: String, caPem: ByteArray): String
    @JvmStatic external fun nexusSendText(directory: String, origin: String, question: String, caPem: ByteArray, callback: NativeEventCallback?): Array<String?>
    @JvmStatic external fun create(runtimes: Array<String>, library: String?, tokens: Int, execution: String?, options: String?): Long
    @JvmStatic external fun open(engine: Long, path: String, prompt: String?, limit: Int, images: Boolean, audio: Boolean, sampling: String?, thinking: Boolean): Long
    @JvmStatic external fun conversationThinking(session: Long, enabled: Boolean)
    @JvmStatic external fun conversationCompaction(session: Long, enabled: Boolean)
    @JvmStatic external fun prepare(session: Long)
    @JvmStatic external fun streamOrdered(session: Long, text: String, image: ByteArray?, audio: ByteArray?, imageBeforeText: Boolean, callback: NativeEventCallback)
    @JvmStatic external fun stream(session: Long, text: String, image: ByteArray?, audio: ByteArray?, callback: NativeEventCallback)
    @JvmStatic external fun cancel(session: Long)
    @JvmStatic external fun history(session: Long): String
    @JvmStatic external fun restore(session: Long, history: String)
    @JvmStatic external fun closeSession(session: Long)
    @JvmStatic external fun closeEngine(engine: Long)
    @JvmStatic external fun openAgent(engine: Long, path: String, prompt: String?, limit: Int, sampling: String?, thinking: Boolean, registration: String, tools: NativeToolCallback): Long
    @JvmStatic external fun prepareAgent(agent: Long)
    @JvmStatic external fun streamAgent(agent: Long, text: String, image: ByteArray?, audio: ByteArray?, imageBeforeText: Boolean, callback: NativeAgentEventCallback)
    @JvmStatic external fun cancelAgent(agent: Long)
    @JvmStatic external fun closeAgent(agent: Long)
    @JvmStatic external fun agentCheckpoint(agent: Long, snapshot: String?): String
    @JvmStatic external fun agentCompaction(agent: Long, enabled: Boolean)
    @JvmStatic external fun modelsTransfer(root: String, operation: String, value: String, host: String?): String
    @JvmStatic external fun modelsList(root: String): String
    @JvmStatic external fun modelsAdopt(root: String, spec: String, path: String): String
    @JvmStatic external fun storageOpen(path: String): Long
    @JvmStatic external fun storageRequest(store: Long, operation: String, payload: String): String
    @JvmStatic external fun storageClose(store: Long)
    @JvmStatic external fun workflowAvailable(): Boolean
    @JvmStatic external fun taskCommand(path: String, command: String): String
    @JvmStatic external fun workflowOpen(path: String, definition: String, registration: String, engine: Long, tools: NativeToolCallback): Long
    @JvmStatic external fun workflowOpenJob(path: String, job: String, registration: String, engine: Long, tools: NativeToolCallback): Long
    @JvmStatic external fun workflowRunNext(workflow: Long): String
    @JvmStatic external fun workflowRunUntilBlocked(workflow: Long): String
    @JvmStatic external fun workflowProgress(workflow: Long): String
    @JvmStatic external fun workflowRecover(workflow: Long): String
    @JvmStatic external fun workflowReconcile(workflow: Long, step: String, succeeded: Boolean, evidence: String): String
    @JvmStatic external fun workflowCancel(workflow: Long)
    @JvmStatic external fun workflowClose(workflow: Long)
    @JvmStatic external fun semanticOpen(model: String, directory: String, profile: String): Long
    @JvmStatic external fun semanticPut(index: Long, id: Long, key: String, content: String, images: Array<ByteArray>, metadata: String)
    @JvmStatic external fun semanticRemove(index: Long, id: Long, key: String)
    @JvmStatic external fun semanticSearch(index: Long, query: String, limit: Int): String
    @JvmStatic external fun semanticClose(index: Long)
}
