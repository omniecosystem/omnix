package xyz.omniecosystem.omnix

/** Core artifact registry. These blocking operations belong on a host IO executor. */
object OmnixModelRegistry {
    /** Returns Core's installed-model JSON records without opening inference. */
    @JvmStatic fun list(root: String): String = NativeBindings.modelsList(root)

    /** Validates and registers a legacy file in place. The source stays at its current path. */
    @JvmStatic fun adopt(root: String, specification: String, path: String): String =
        NativeBindings.modelsAdopt(root, specification, path)

    /** Reserves a durable destination for a host-managed transfer. Returns Core JSON. */
    @JvmStatic fun reserve(root: String, specification: String, host: String? = null): String =
        NativeBindings.modelsTransfer(root, "reserve", specification, host)

    /** Returns recoverable reservations as Core JSON. */
    @JvmStatic fun pending(root: String, host: String? = null): String = NativeBindings.modelsTransfer(root, "pending", "", host)

    /** Verifies a stopped writer's bytes and publishes the installed artifact atomically. */
    @JvmStatic fun complete(root: String, reservation: String): String =
        NativeBindings.modelsTransfer(root, "complete", reservation, null)
}
