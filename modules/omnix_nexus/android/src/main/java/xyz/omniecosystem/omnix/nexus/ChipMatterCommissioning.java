// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

import chip.devicecontroller.ChipDeviceController;
import chip.devicecontroller.DeviceAttestationDelegate;
import chip.devicecontroller.AttestationInfo;
import chip.devicecontroller.ICDDeviceInfo;
import java.util.concurrent.TimeUnit;

/** LAN commissioning for an already network-reachable device, not BLE setup. */
final class ChipMatterCommissioning implements ChipDeviceController.CompletionListener, DeviceAttestationDelegate {
    private final ChipDeviceController controller;
    private final MatterPairingAttempt attempt;

    ChipMatterCommissioning(ChipDeviceController controller, MatterPairingJournal journal, String node) throws Exception {
        this.controller = controller;
        attempt = new MatterPairingAttempt(journal, node);
    }

    void run(long node, String address, int port, int discriminator, long setupCode) throws Exception {
        try {
            controller.setCompletionListener(this);
            controller.setDeviceAttestationDelegate(120, this);
            controller.pairDeviceWithAddress(node, address, port, discriminator, setupCode, (byte[]) null);
            attempt.sdkCompletion.get(180, TimeUnit.SECONDS);
            attempt.commitVerified();
        } catch (Exception error) {
            attempt.persistFailure(error);
            // Cancellation is asynchronous. Retain this listener/controller;
            // failed bindings cannot begin a new attempt in this process.
            try { controller.stopDevicePairing(node); }
            catch (Exception stopError) { error.addSuppressed(stopError); }
            if (error instanceof InterruptedException) Thread.currentThread().interrupt();
            throw error;
        } catch (Error error) {
            attempt.persistFailure(error);
            throw error;
        }
    }

    @Override public void onDeviceAttestationCompleted(long pointer, AttestationInfo info, long result) {
        // Failed/out-of-order attestation is cancelled by the waiting worker.
        // Do not use the pointer after waking cancellation on that path.
        if (!attempt.attestation(result)) return;
        try { controller.continueCommissioning(pointer, false); } // Never ignore an attestation failure.
        catch (Throwable error) { attempt.sdkFailure(error); }
    }
    @Override public void onCommissioningComplete(long node, long result) { attempt.commissioned(node, result); }
    @Override public void onPairingComplete(long result) {
        if (result != 0) attempt.sdkFailure(new IllegalStateException("Pairing failed"));
        // PASE success is not commissioning or attestation success.
    }
    @Override public void onError(Throwable error) { attempt.sdkFailure(error); }
    @Override public void onConnectDeviceComplete() {}
    @Override public void onStatusUpdate(int status) {}
    @Override public void onPairingDeleted(long result) {}
    @Override public void onReadCommissioningInfo(int a, int b, int c, int d) {}
    @Override public void onCommissioningStatusUpdate(long node, String stage, long result) {}
    @Override public void onCommissioningStageStart(long node, String stage) {}
    @Override public void onNotifyChipConnectionClosed() {}
    @Override public void onCloseBleComplete() {}
    @Override public void onOpCSRGenerationComplete(byte[] csr) {}
    @Override public void onICDRegistrationInfoRequired() { attempt.sdkFailure(new IllegalStateException("ICD onboarding is not supported by this LAN path")); }
    @Override public void onICDRegistrationComplete(long result, ICDDeviceInfo info) {}
}
