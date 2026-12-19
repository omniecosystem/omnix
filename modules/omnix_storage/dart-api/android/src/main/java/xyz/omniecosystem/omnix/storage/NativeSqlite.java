package xyz.omniecosystem.omnix.storage;

/**
 * Engine-independent entry point to Omnix Storage's relational backend.
 *
 * <p>Enable the sqlite component in Native Assets before using this API. Calls
 * are synchronous: use a worker thread. The host owns database schemas and
 * migrations. SQL and parameters must originate from trusted application code.
 */
public final class NativeSqlite {
    static {
        System.loadLibrary("omnix_storage_bridge");
    }

    private NativeSqlite() {}

    /** Executes a generic storage request and returns its JSON result. */
    public static native String request(String path, String operation, String payload);
}
