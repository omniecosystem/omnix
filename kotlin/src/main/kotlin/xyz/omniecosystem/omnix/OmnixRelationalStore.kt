package xyz.omniecosystem.omnix

/** Trusted host SQL uses Omnix Storage's existing parameterized, atomic protocol. */
class OmnixRelationalStore(path: String) : AutoCloseable {
    private var handle = NativeBindings.storageOpen(path)
    @Synchronized fun request(operation: String, payload: String): String {
        check(handle != 0L) { "Storage is closed" }
        return NativeBindings.storageRequest(handle, operation, payload)
    }
    @Synchronized override fun close() {
        if (handle == 0L) return
        NativeBindings.storageClose(handle)
        handle = 0
    }
}
