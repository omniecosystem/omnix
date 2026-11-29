// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

import java.util.Arrays;
import java.util.concurrent.atomic.AtomicInteger;

/** Hermetic JVM contract tests. No JNI, Android installation, network or real fabric. */
public final class MatterSdkHostTest {
    private interface Checked { void run() throws Exception; }
    private static int assertions;
    private static void check(boolean value) {
        assertions++;
        if (!value) throw new AssertionError("Contract check failed: " + assertions);
    }
    private static void rejects(Checked operation) throws Exception {
        try { operation.run(); } catch (IllegalArgumentException expected) { assertions++; return; }
        throw new AssertionError("Expected rejection");
    }

    public static void main(String[] args) throws Exception {
        AtomicInteger calls = new AtomicInteger();
        long[] lastNode = {0};
        MatterSdkAccess sdk = new MatterSdkAccess() {
            public int[] onOffEndpoints(long node) { calls.incrementAndGet(); return new int[]{7, 2}; }
            public void setOnOff(long node, int endpoint, boolean on) { calls.incrementAndGet(); lastNode[0] = node; }
            public boolean readOnOff(long node, int endpoint) { calls.incrementAndGet(); return true; }
        };
        String[][] catalogue = { new String[]{"123", "2", "18446744004990074879"} };
        MatterSdkHost host = new MatterSdkHost(sdk, () -> catalogue[0]);
        check(Arrays.equals(host.hostListPairedNodes(), new String[]{"2", "123", "18446744004990074879"}));
        check(calls.get() == 0); // Catalogue listing never contacts the SDK.
        check(Arrays.equals(host.hostOnOffEndpoints("123"), new int[]{2, 7}));
        host.hostSetOnOff("18446744004990074879", 7, true);
        check(Long.toUnsignedString(lastNode[0]).equals("18446744004990074879"));
        check(host.hostReadOnOff("123", 2));
        int before = calls.get();
        for (String invalid : new String[]{"0", "01", "-1", "18446744073709551615", "456"})
            rejects(() -> host.hostOnOffEndpoints(invalid));
        rejects(() -> host.hostSetOnOff("123", 0, true));
        check(calls.get() == before);
        catalogue[0] = new String[]{"2"};
        rejects(() -> host.hostSetOnOff("123", 2, true)); // Revocation takes effect on the next call.
        check(calls.get() == before);
        catalogue[0] = new String[]{"2", "2"};
        rejects(host::hostListPairedNodes);
        catalogue[0] = new String[]{};
        check(host.hostListPairedNodes().length == 0);
        check(calls.get() == before);
        for (int[] invalid : new int[][]{ {0}, {65536}, {2, 2}, new int[33] })
            rejects(() -> MatterSdkHost.endpoints(invalid));
        check(Arrays.equals(MatterSdkHost.endpoints(new int[]{}), new int[]{}));
        System.out.println("MatterSdkHost: " + assertions + " contract checks passed");
    }
}
