// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

import java.util.concurrent.CompletableFuture;

/** Callback gate. Persistence happens on the caller's SDK worker, not callbacks. */
final class MatterPairingAttempt {
    private enum State { PENDING, SDK_COMPLETE, VERIFIED, FAILED }
    private final MatterPairingJournal journal;
    private final String node;
    private final long attempt;
    final CompletableFuture<Void> sdkCompletion = new CompletableFuture<>();
    private State state = State.PENDING;
    private boolean attested;

    MatterPairingAttempt(MatterPairingJournal journal, String node) throws Exception {
        MatterSdkHost.nodeId(node);
        this.journal = java.util.Objects.requireNonNull(journal);
        this.node = node;
        this.attempt = journal.begin(node); // Durable before any SDK operation.
        if (attempt <= 0) throw new IllegalStateException("Invalid persisted attempt");
    }

    synchronized boolean attestation(long result) {
        if (state == State.VERIFIED || state == State.FAILED) return false;
        if (result != 0 || attested || state != State.PENDING) {
            sdkFailure(new IllegalStateException("Device attestation failed or arrived out of order"));
            return false;
        }
        attested = true;
        return true;
    }

    synchronized void commissioned(long nodeId, long result) {
        if (state == State.VERIFIED || state == State.FAILED) return;
        if (!Long.toUnsignedString(nodeId).equals(node) || result != 0 || !attested || state != State.PENDING) {
            sdkFailure(new IllegalStateException("Commissioning did not complete with verified attestation"));
            return;
        }
        state = State.SDK_COMPLETE;
        sdkCompletion.complete(null);
    }

    synchronized void sdkFailure(Throwable error) {
        if (state == State.VERIFIED || state == State.FAILED) return;
        state = State.FAILED;
        sdkCompletion.completeExceptionally(error);
    }

    synchronized void commitVerified() throws Exception {
        if (state != State.SDK_COMPLETE || !attested)
            throw new IllegalStateException("No verified SDK completion to persist");
        journal.verified(attempt, node);
        state = State.VERIFIED;
    }

    synchronized void persistFailure(Throwable original) {
        if (state == State.VERIFIED) return;
        state = State.FAILED;
        sdkCompletion.completeExceptionally(original);
        try { journal.failed(attempt, node); }
        catch (Exception error) { original.addSuppressed(error); }
    }
}
