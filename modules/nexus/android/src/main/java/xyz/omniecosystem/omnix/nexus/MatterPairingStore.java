// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

/**
 * Fabric-scoped catalogue backed by omnix_storage SQLite through the same Nexus
 * bridge. Requires the explicit matter-pairing-sqlite feature. Calls are blocking
 * worker operations, not UI entrypoints. SDK keys and setup codes are not stored.
 * Scope must match ChipMatterSdkAccess.fabricScope(). No automatic node adoption.
 */
public final class MatterPairingStore implements MatterPairingJournal, AutoCloseable {
    private long handle;
    private long pendingAttempt;
    private final String scope;

    public MatterPairingStore(String absolutePath, String fabricScope) {
        scope = java.util.Objects.requireNonNull(fabricScope);
        handle = nativeOpen(absolutePath, fabricScope);
        if (handle <= 0) throw new IllegalStateException("Pairing store did not open");
    }

    private long openHandle() {
        if (handle == 0) throw new IllegalStateException("Pairing store is closed");
        return handle;
    }
    public String fabricScope() { return scope; }
    public synchronized long begin(String node) {
        if (pendingAttempt != 0) throw new IllegalStateException("A pairing attempt is already pending");
        long attempt = nativeBegin(openHandle(), node);
        pendingAttempt = attempt;
        return attempt;
    }
    public synchronized void verified(long attempt, String node) { finish(attempt, node, true); }
    public synchronized void failed(long attempt, String node) { finish(attempt, node, false); }
    private void finish(long attempt, String node, boolean verified) {
        if (attempt <= 0 || pendingAttempt != attempt) throw new IllegalStateException("Pairing attempt is not owned by this journal");
        nativeFinish(openHandle(), attempt, node, verified);
        pendingAttempt = 0;
    }
    public synchronized String[] pairedNodeIds() { return nativeNodes(openHandle()); }
    public synchronized String state(String node) { return nativeState(openHandle(), node); }
    /** Removes local action eligibility only; does not remotely unpair a device. */
    public synchronized void revoke(String node) { nativeRevoke(openHandle(), node); }
    public synchronized void close() {
        if (pendingAttempt != 0) throw new IllegalStateException("Cannot close a journal with unresolved SDK work");
        if (handle != 0) { long previous = handle; handle = 0; nativeClose(previous); }
    }

    private static native long nativeOpen(String path, String scope);
    private static native long nativeBegin(long handle, String node);
    private static native void nativeFinish(long handle, long attempt, String node, boolean verified);
    private static native String[] nativeNodes(long handle);
    private static native String nativeState(long handle, String node);
    private static native void nativeRevoke(long handle, String node);
    private static native void nativeClose(long handle);
}
