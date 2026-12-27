// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

import java.math.BigInteger;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashSet;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Process-retained, bounded JNI owner for an explicitly configured SDK controller.
 * Invoke blocking host methods from FRB workers, never the UI or SDK callback thread.
 * No Activity, test PAA, test vendor ID, commissioning bypass or model is retained.
 * The SDK/controller and pending callbacks remain owned until process exit.
 */
public final class MatterSdkHost {
    private static final BigInteger MAX_NODE = new BigInteger("18446744004990074879");
    private final MatterSdkAccess sdk;
    private final MatterPairingCatalogue catalogue;
    private final AtomicBoolean blocked = new AtomicBoolean();
    private volatile Thread workerThread;
    private final ThreadPoolExecutor worker = new ThreadPoolExecutor(
        1, 1, 0L, TimeUnit.MILLISECONDS, new ArrayBlockingQueue<>(4), runnable -> {
            Thread thread = new Thread(runnable, "omnix-matter-sdk");
            thread.setDaemon(true);
            workerThread = thread;
            return thread;
        }, new ThreadPoolExecutor.AbortPolicy());

    public MatterSdkHost(MatterSdkAccess sdk, MatterPairingCatalogue catalogue) {
        this.sdk = java.util.Objects.requireNonNull(sdk);
        this.catalogue = java.util.Objects.requireNonNull(catalogue);
    }

    private <T> T dispatch(Callable<T> operation) throws Exception {
        if (Thread.currentThread() == workerThread)
            throw new IllegalStateException("Reentrant Matter host call on SDK worker");
        if (blocked.get()) throw new IllegalStateException("Matter host requires process restart");
        // Rejected admission does not poison native state. Never cancel SDK work.
        var pending = worker.submit(() -> {
            if (blocked.get()) throw new IllegalStateException("Matter host blocked");
            return operation.call();
        });
        try {
            return pending.get(100, TimeUnit.SECONDS);
        } catch (InterruptedException error) {
            blocked.set(true);
            Thread.currentThread().interrupt();
            throw error;
        } catch (TimeoutException error) {
            blocked.set(true);
            throw error;
        } catch (ExecutionException error) {
            if (error.getCause() instanceof Exception) throw (Exception) error.getCause();
            throw new IllegalStateException("Matter SDK operation failed", error.getCause());
        }
    }

    static BigInteger nodeId(String text) {
        if (text == null || !text.matches("[1-9][0-9]{0,19}"))
            throw new IllegalArgumentException("Invalid operational node ID");
        BigInteger node = new BigInteger(text);
        if (node.compareTo(MAX_NODE) > 0) throw new IllegalArgumentException("Reserved node ID");
        return node;
    }

    private String[] pairedNodes() throws Exception {
        String[] nodes = catalogue.pairedNodeIds();
        if (nodes == null || nodes.length > 128) throw new IllegalArgumentException("Invalid paired catalogue");
        nodes = nodes.clone();
        HashSet<String> unique = new HashSet<>();
        for (String node : nodes) {
            nodeId(node);
            if (!unique.add(node)) throw new IllegalArgumentException("Duplicate paired node");
        }
        Arrays.sort(nodes, Comparator.comparing(MatterSdkHost::nodeId));
        return nodes;
    }

    private long authorized(String node) throws Exception {
        BigInteger id = nodeId(node);
        if (!Arrays.asList(pairedNodes()).contains(node))
            throw new IllegalArgumentException("Node is not in the authorized fabric catalogue");
        // The SDK takes Java long bit patterns for unsigned operational IDs.
        return id.longValue();
    }

    static int[] endpoints(int[] values) {
        if (values == null || values.length > 32) throw new IllegalArgumentException("Invalid endpoint inventory");
        int[] result = values.clone();
        Arrays.sort(result);
        for (int i = 0; i < result.length; i++) {
            if (result[i] < 1 || result[i] > 65535 || (i > 0 && result[i] == result[i - 1]))
                throw new IllegalArgumentException("Invalid or duplicate On/Off endpoint");
        }
        return result;
    }

    private long target(String node, int endpoint) throws Exception {
        if (endpoint < 1 || endpoint > 65535) throw new IllegalArgumentException("Invalid endpoint");
        return authorized(node);
    }

    public String[] hostListPairedNodes() throws Exception { return dispatch(this::pairedNodes); }

    public int[] hostOnOffEndpoints(String node) throws Exception {
        return dispatch(() -> endpoints(sdk.onOffEndpoints(authorized(node))));
    }

    public void hostSetOnOff(String node, int endpoint, boolean on) throws Exception {
        dispatch(() -> { sdk.setOnOff(target(node, endpoint), endpoint, on); return null; });
    }

    public boolean hostReadOnOff(String node, int endpoint) throws Exception {
        return dispatch(() -> sdk.readOnOff(target(node, endpoint), endpoint));
    }
}
