// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

import chip.devicecontroller.AttestationTrustStoreDelegate;
import chip.devicecontroller.ControllerParams;
import java.io.File;
import java.security.SecureRandom;

/** Native LAN controller for a single fabric. Call from an application worker. */
public final class MatterLanController {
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
