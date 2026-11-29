// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

/** Hermetic callback-order and commit-gate tests, without Android/JNI/network. */
public final class MatterPairingAttemptTest {
    private static final class Journal implements MatterPairingJournal {
        int begins, verified, failed;
        boolean failCommit;
        public String fabricScope() { return "a".repeat(64); }
        public long begin(String node) { return ++begins; }
        public void verified(long attempt, String node) {
            if (failCommit) throw new IllegalStateException("Storage failed");
            verified++;
        }
        public void failed(long attempt, String node) { failed++; }
        public String[] pairedNodeIds() { return new String[0]; }
    }
    private interface Checked { void run() throws Exception; }
    private static int assertions;
    private static void check(boolean value) { assertions++; if (!value) throw new AssertionError("Check " + assertions); }
    private static void rejects(Checked operation) throws Exception {
        try { operation.run(); } catch (IllegalStateException | IllegalArgumentException expected) { assertions++; return; }
        throw new AssertionError("Expected rejection");
    }
    public static void main(String[] args) throws Exception {
        Journal journal = new Journal();
        var attempt = new MatterPairingAttempt(journal, "123");
        check(journal.begins == 1);
        rejects(attempt::commitVerified);
        attempt.attestation(0);
        rejects(attempt::commitVerified);
        attempt.commissioned(123, 0);
        check(journal.verified == 0); // Callbacks do not write SQLite.
        attempt.commitVerified();
        check(journal.verified == 1);
        rejects(attempt::commitVerified);
        attempt.sdkFailure(new IllegalStateException("late"));
        check(journal.verified == 1);

        for (int failure : new int[]{0,1,2,3,4}) {
            Journal bad = new Journal();
            var gate = new MatterPairingAttempt(bad, "123");
            if (failure == 0) gate.commissioned(123,0); // Missing attestation.
            else {
                gate.attestation(failure == 1 ? 1 : 0);
                gate.commissioned(failure == 2 ? 456 : 123, failure == 3 ? 1 : 0);
                if (failure == 4) gate.sdkFailure(new IllegalStateException("late before commit"));
            }
            rejects(gate::commitVerified);
            gate.persistFailure(new IllegalStateException("failed"));
            gate.attestation(0);
            gate.commissioned(123,0);
            rejects(gate::commitVerified);
            check(bad.verified == 0 && bad.failed == 1);
        }
        Journal broken = new Journal(); broken.failCommit = true;
        var gate = new MatterPairingAttempt(broken,"123");
        gate.attestation(0); gate.commissioned(123,0);
        rejects(gate::commitVerified);
        gate.persistFailure(new IllegalStateException("Storage error"));
        check(broken.verified == 0 && broken.failed == 1);
        MatterCommissioningInput.validate("123","192.168.1.5",5540,3840,20202021);
        for (String address : new String[]{"example.com","127.1","001.2.3.4","http://127.0.0.1","256.1.1.1"})
            rejects(() -> MatterCommissioningInput.validate("123",address,5540,3840,20202021));
        for (long code : new long[]{0,11111111,12345678,87654321,99999999})
            rejects(() -> MatterCommissioningInput.validate("123","127.0.0.1",5540,3840,code));
        System.out.println("MatterPairingAttempt: " + assertions + " checks passed");
    }
}
