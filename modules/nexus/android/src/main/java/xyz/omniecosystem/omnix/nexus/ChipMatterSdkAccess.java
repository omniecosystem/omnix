// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

import chip.devicecontroller.ChipClusters;
import chip.devicecontroller.ChipDeviceController;
import chip.devicecontroller.GetConnectedDeviceCallbackJni;
import chip.devicecontroller.ControllerParams;
import chip.devicecontroller.AttestationTrustStoreDelegate;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

/**
 * Official SDK binding for an existing, explicitly configured controller.
 * Controller setup, trust roots, platform initialization and pairing belong to
 * the host. Any native failure poisons this binding: callbacks and unreleased
 * pointers are retained rather than freed underneath pending native work.
 */
public final class ChipMatterSdkAccess implements MatterSdkAccess {
    private final ChipDeviceController controller;
    private final List<Object> retained = new ArrayList<>();
    private boolean failed;
    private final String fabricScope;
    private final java.util.concurrent.locks.ReentrantLock sdkLease = new java.util.concurrent.locks.ReentrantLock();

    public ChipMatterSdkAccess(ChipDeviceController controller) {
        this(controller, null);
    }

    private ChipMatterSdkAccess(ChipDeviceController controller, String scope) {
        this.controller = java.util.Objects.requireNonNull(controller);
        fabricScope = scope;
    }

    /**
     * Creates a private controller with certificate validation and full completion
     * required. Host supplies persistent operational certificates and authenticated
     * PAA roots. Test vendor IDs and verification-skipping settings are rejected.
     * Initialize AndroidChipPlatform before calling; no platform is created here.
     */
    public static ChipMatterSdkAccess createForCommissioning(ControllerParams params, AttestationTrustStoreDelegate trust) throws Exception {
        java.util.Objects.requireNonNull(params);
        java.util.Objects.requireNonNull(trust);
        if (params.getSkipAttestationCertificateValidation() || params.getSkipCommissioningComplete()
            || params.getControllerVendorId() < 1 || params.getControllerVendorId() > 0xFFF0
            || params.getFabricId() == 0 || params.getRootCertificate() == null || params.getRootCertificate().length == 0)
            throw new IllegalArgumentException("Commissioning requires production identity, persistent root and full verification");
        MatterSdkHost.nodeId(Long.toUnsignedString(params.getAdminSubject()));
        var digest = java.security.MessageDigest.getInstance("SHA-256");
        digest.update("omnix-matter-fabric-v1".getBytes(java.nio.charset.StandardCharsets.UTF_8));
        digest.update(params.getRootCertificate());
        digest.update(java.nio.ByteBuffer.allocate(16).putLong(params.getFabricId()).putLong(params.getAdminSubject()).array());
        StringBuilder scope = new StringBuilder();
        for (byte value : digest.digest()) scope.append(String.format(java.util.Locale.ROOT, "%02x", value));
        var controller = new ChipDeviceController(params);
        if (controller.getDeviceControllerPtr() == 0) throw new IllegalStateException("Matter SDK controller did not initialize");
        controller.setAttestationTrustStoreDelegate(trust);
        return new ChipMatterSdkAccess(controller, scope.toString());
    }

    public String fabricScope() {
        if (fabricScope == null) throw new IllegalStateException("Existing-controller binding is control-only");
        return fabricScope;
    }

    /**
     * Pairs a reachable LAN device with explicit host authorization. Serialized
     * against SDK reads/commands. Never invoke on the UI or SDK callback thread.
     * No BLE/Wi-Fi/Thread provisioning, discovery, PIN logging or automatic retry.
     */
    public void commissionLan(MatterPairingJournal journal, String node, String address, int port, int discriminator, long setupCode) throws Exception {
        MatterCommissioningInput.validate(node, address, port, discriminator, setupCode);
        if (!sdkLease.tryLock()) throw new java.util.concurrent.RejectedExecutionException("Matter SDK is busy");
        try {
            if (failed) throw new IllegalStateException("Matter SDK requires process restart after failure");
            if (!fabricScope().equals(journal.fabricScope())) throw new IllegalArgumentException("Pairing journal belongs to a different fabric");
            var commissioning = new ChipMatterCommissioning(controller, journal, node);
            retained.add(commissioning);
            try {
                commissioning.run(MatterSdkHost.nodeId(node).longValue(), address, port, discriminator, setupCode);
                retained.clear();
            } catch (Exception error) { failed = true; throw error; }
            catch (Error error) { failed = true; throw error; }
        } finally { sdkLease.unlock(); }
    }

    private interface DeviceOperation<T> { T run(long pointer, long deadline) throws Exception; }

    private <T> T await(CompletableFuture<T> future, long deadline, int seconds) throws Exception {
        long remaining = Math.min(deadline - System.nanoTime(), TimeUnit.SECONDS.toNanos(seconds));
        if (remaining <= 0) throw new java.util.concurrent.TimeoutException("Matter SDK deadline exceeded");
        return future.get(remaining, TimeUnit.NANOSECONDS);
    }

    private <T> T device(long node, DeviceOperation<T> operation) throws Exception {
        if (!sdkLease.tryLock()) throw new java.util.concurrent.RejectedExecutionException("Matter SDK is busy");
        try {
            if (failed) throw new IllegalStateException("Matter SDK requires process restart after failure");
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(90);
            try {
                CompletableFuture<Long> connected = new CompletableFuture<>();
                var callback = new GetConnectedDeviceCallbackJni.GetConnectedDeviceCallback() {
                    public void onDeviceConnected(long pointer) { connected.complete(pointer); }
                    public void onConnectionFailure(long id, Exception error) { connected.completeExceptionally(error); }
                };
                retained.add(callback);
                controller.getConnectedDevicePointer(node, callback);
                long pointer = await(connected, deadline, 60);
                if (pointer == 0) throw new IllegalStateException("Invalid connected device pointer");
                T answer = operation.run(pointer, deadline);
                controller.releaseConnectedDevicePointer(pointer);
                retained.clear();
                return answer;
            } catch (Exception error) {
                failed = true;
                if (error instanceof InterruptedException) Thread.currentThread().interrupt();
                throw error;
            } catch (Error error) {
                failed = true;
                throw error;
            }
        } finally { sdkLease.unlock(); }
    }

    @Override
    public int[] onOffEndpoints(long node) throws Exception {
        return device(node, (pointer, deadline) -> {
            CompletableFuture<List<Integer>> parts = new CompletableFuture<>();
            var callback = new ChipClusters.DescriptorCluster.PartsListAttributeCallback() {
                public void onSuccess(List<Integer> values) { parts.complete(values); }
                public void onError(Exception error) { parts.completeExceptionally(error); }
            };
            retained.add(callback);
            new ChipClusters.DescriptorCluster(pointer, 0).readPartsListAttribute(callback);
            List<Integer> values = await(parts, deadline, 30);
            if (values == null || values.size() > 32) throw new IllegalStateException("Invalid Descriptor parts list");
            int[] endpoints = MatterSdkHost.endpoints(values.stream().mapToInt(Integer::intValue).toArray());
            List<Integer> supported = new ArrayList<>();
            for (int endpoint : endpoints) {
                CompletableFuture<List<Long>> servers = new CompletableFuture<>();
                var serverCallback = new ChipClusters.DescriptorCluster.ServerListAttributeCallback() {
                    public void onSuccess(List<Long> clusters) { servers.complete(clusters); }
                    public void onError(Exception error) { servers.completeExceptionally(error); }
                };
                retained.add(serverCallback);
                new ChipClusters.DescriptorCluster(pointer, endpoint).readServerListAttribute(serverCallback);
                List<Long> clusters = await(servers, deadline, 30);
                if (clusters == null || clusters.size() > 256) throw new IllegalStateException("Invalid Descriptor server list");
                if (clusters.stream().anyMatch(id -> id == null || id < 0 || id > 0xffffffffL)
                    || new java.util.HashSet<>(clusters).size() != clusters.size())
                    throw new IllegalStateException("Invalid Descriptor cluster IDs");
                if (clusters.contains(ChipClusters.OnOffCluster.CLUSTER_ID)) supported.add(endpoint);
            }
            return supported.stream().mapToInt(Integer::intValue).toArray();
        });
    }

    @Override
    public void setOnOff(long node, int endpoint, boolean on) throws Exception {
        device(node, (pointer, deadline) -> {
            CompletableFuture<Void> result = new CompletableFuture<>();
            var callback = new ChipClusters.DefaultClusterCallback() {
                public void onSuccess() { result.complete(null); }
                public void onError(Exception error) { result.completeExceptionally(error); }
            };
            retained.add(callback);
            var cluster = new ChipClusters.OnOffCluster(pointer, endpoint);
            if (on) cluster.on(callback); else cluster.off(callback);
            await(result, deadline, 30);
            return null;
        });
    }

    @Override
    public boolean readOnOff(long node, int endpoint) throws Exception {
        return device(node, (pointer, deadline) -> {
            CompletableFuture<Boolean> result = new CompletableFuture<>();
            var callback = new ChipClusters.BooleanAttributeCallback() {
                public void onSuccess(boolean value) { result.complete(value); }
                public void onError(Exception error) { result.completeExceptionally(error); }
            };
            retained.add(callback);
            new ChipClusters.OnOffCluster(pointer, endpoint).readOnOffAttribute(callback);
            return await(result, deadline, 30);
        });
    }
}
