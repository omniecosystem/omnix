// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

import android.content.Context;
import chip.devicecontroller.AttestationTrustStoreDelegate;
import chip.devicecontroller.ChipDeviceController;
import chip.devicecontroller.ControllerParams;
import java.io.File;
import java.nio.ByteBuffer;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Objects;

/** Native LAN controller for a single fabric. Call from an application worker. */
public final class MatterLanController {
    private static ChipDeviceController privateController;
    private final ChipMatterSdkAccess sdk;
    private final MatterPairingStore journal;
    private final MatterSdkHost host;
    private final SecureRandom random = new SecureRandom();

    /**
     * Initialize the Android CHIP platform and load Omnix's journal JNI first.
     * The application supplies its persistent production identity and trust.
     * Retain one owner per process, including after an error.
     */
    public static MatterLanController open(ControllerParams params, AttestationTrustStoreDelegate trust,
                                           File database) throws Exception {
        if (!database.isAbsolute()) throw new IllegalArgumentException("Expected an absolute pairing database path");
        return new MatterLanController(ChipMatterSdkAccess.createForCommissioning(params, trust), database);
    }

    /**
     * Opens a per-install fabric using the private-fabric SDK artifact. The host
     * must verify that artifact at build time and supply approved attestation trust.
     * Uses the SDK's built-in issuer and Android Keystore-backed persistence.
     */
    public static synchronized MatterLanController openPrivate(
        Context context, int vendor, AttestationTrustStoreDelegate trust, List<byte[]> cdKeys) throws Exception {
        if (vendor < 1 || vendor > 0xFFF0) throw new IllegalArgumentException("Expected a production Matter vendor ID");
        Objects.requireNonNull(trust);
        if (cdKeys == null || cdKeys.isEmpty()) throw new IllegalArgumentException("Missing production CD trust");
        if (privateController != null) throw new IllegalStateException("Private Matter controller already initialized");
        var storage = MatterAndroidPlatform.initializePrivate(context);
        byte[] ipk = storage.identityProtectionKey();
        try {
            privateController = new ChipDeviceController(ControllerParams.newBuilder()
                .setControllerVendorId(vendor).setUdpListenPort(0).setIpk(ipk)
                .setSkipAttestationCertificateValidation(false).build());
        } finally {
            Arrays.fill(ipk, (byte) 0);
        }
        var controller = privateController;
        if (controller.getDeviceControllerPtr() == 0 || controller.getCompressedFabricId() == 0)
            throw new IllegalStateException("Could not open private Matter fabric");
        var identity = ByteBuffer.allocate(20).putInt(vendor).putLong(controller.getCompressedFabricId())
            .putLong(controller.getControllerNodeId()).array();
        storage.bindControllerIdentity(identity);
        controller.setAttestationTrustStoreDelegate(trust, cdKeys);
        byte[] fingerprint = MessageDigest.getInstance("SHA-256").digest(identity);
        StringBuilder scope = new StringBuilder();
        for (byte value : fingerprint) scope.append(String.format(Locale.ROOT, "%02x", value));
        return new MatterLanController(new ChipMatterSdkAccess(controller, scope.toString()),
            new File(context.getNoBackupFilesDir(), "omnix-matter-pairings.sqlite"));
    }

    MatterLanController(ChipMatterSdkAccess sdk, File database) {
        this.sdk = sdk;
        journal = new MatterPairingStore(database.getPath(), sdk.fabricScope());
        host = new MatterSdkHost(sdk, journal);
    }

    /** Assigns a new operational node ID, then persists only verified commissioning. */
    public synchronized String addDevice(String address, int port, int discriminator, long setupCode) throws Exception {
        // Random IDs avoid recycling the IDs of failed or revoked attempts.
        String node = Long.toString(1 + (random.nextLong() & 0x3fff_ffff_ffff_ffffL));
        sdk.commissionLan(journal, node, address, port, discriminator, setupCode);
        return node;
    }

    public synchronized String[] pairedNodes() throws Exception { return host.hostListPairedNodes(); }
    public synchronized int[] onOffEndpoints(String node) throws Exception { return host.hostOnOffEndpoints(node); }
    public synchronized boolean readOnOff(String node, int endpoint) throws Exception { return host.hostReadOnOff(node, endpoint); }

    public synchronized boolean setAndReadOnOff(String node, int endpoint, boolean on) throws Exception {
        host.hostSetOnOff(node, endpoint, on);
        return host.hostReadOnOff(node, endpoint);
    }
}
