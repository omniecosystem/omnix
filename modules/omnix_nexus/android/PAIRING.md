# Verified LAN commissioning and durable catalogue

This opt-in Android path commissions a device that is **already reachable by
literal IP address**. It is not BLE discovery, Wi-Fi/Thread credential setup,
QR scanning, a Matter certification claim or a consumer-ready setup screen.

## Build selection

Native Android apps can apply the [Gradle host helper](README.md) and build
the Omnix Kotlin JNI crate for Android with the `matter-android-journal`
feature. Package `libomnix_kotlin.so` and call
`OmnixNexus.hasMatterPairingStore()` before opening the Java
`MatterPairingStore`. This loads the JNI library and checks its journal
capability. Kotlin/Java callers use the controller directly and need no FRB
bridge or Rust frontend registration. A2A and LiteRT-LM remain optional.

Flutter apps can select the same journal through the Dart hook:

```yaml
hooks:
  user_defines:
    omnix_nexus:
      protocols: [matter]
      android:
        matter_backend: android_host
        pairing_storage: sqlite
```

`pairing_storage: sqlite` adds the `matter-pairing-sqlite` Cargo feature, which
composes Nexus's journal with `omnix_storage::RelationalStore` and bundled
rusqlite. It is not included by default, and does not include Qdrant, Core or a
model. The current hook rejects this setting on other backends/platforms.
Rust consumers can select the storage adapter independently.

For Flutter, include the Android sources and `consumer-rules.pro` as described in
[HOST.md](HOST.md). Load the same Nexus bridge for FRB and JNI. No separate JNI
library or external database service is required.

## Host setup

Initialize AndroidChipPlatform once. Supply persisted operational controller
parameters with a nonzero fabric ID, operational root certificate, admin subject
and assigned production vendor ID, plus an authenticated PAA trust-store delegate.
Both certificate-validation bypass and skipped commissioning completion are
rejected. Custom NOC-chain verification is not installed by this adapter.

The PAA source, certificate/revocation policy, persistent operational keys and
vendor identity are host prerequisites. This adapter does not fetch unauthenticated
roots or substitute test certificates. The single-device test harness remains a
separate qualification path, not a release configuration.

`MatterAndroidPlatform.initializePrivate(context)` provides an opt-in protected
CHIP key/value store and a persistent 16-byte IPK for the private-fabric SDK
candidate. Records are encrypted with Android Keystore and stored outside app
backup. Missing keys or damaged credentials fail closed. Use the returned IPK
with the private-fabric SDK and clear the Java byte array after SDK setup.
This storage does not supply production vendor identity or attestation trust.
`initializeDevelopment(context)` uses a separate Keystore alias and storage
directory for fixture testing. Select one profile per application process.

For an SDK-managed private fabric, call `MatterLanController.openPrivate` with
the assigned production vendor ID, a PAA delegate, and the approved DER
certificates that carry the Certification Declaration signing keys. Load the
Omnix journal JNI first, and validate the private-fabric SDK artifact at build
time. The controller binds its SDK identity to the protected store and fails
if that identity changes on reopen. Retain the controller for the application
process and call it from a worker. The checkout's fixture AAR does not support
this path.

On a background worker, a native Android app initializes the platform and
retains one controller per process. Use a private, non-backed-up catalogue
path whose parent already exists. The adapter assigns operational node IDs and
only lists devices admitted by the verified journal.

```java
MatterAndroidPlatform.initialize(context);
// Load Omnix JNI and check the journal capability before opening.
MatterLanController controller = MatterLanController.open(params, trust, database);
String node = controller.addDevice(address, port, discriminator, setupPin);
int[] endpoints = controller.onOffEndpoints(node);
// On reopening the same fabric, use controller.pairedNodes() to restore the list.
```

The lower-level API remains available for a custom host or Dart registration:

```java
ChipMatterSdkAccess sdk = ChipMatterSdkAccess.createForCommissioning(params, trust);
MatterPairingStore store = new MatterPairingStore(privateDatabasePath, sdk.fabricScope());
MatterSdkHost owner = new MatterSdkHost(sdk, store);
// Register owner with the already-loaded Nexus bridge's MatterHostRegistration.
// Obtain explicit user authorization and device setup inputs before pairing.
sdk.commissionLan(store, nodeId, literalAddress, port, discriminator, setupCode);
```

The controller is private to the SDK binding; an existing-controller binding is
control-only. The fabric scope is SHA-256 over a versioned domain, the supplied
operational root, fabric ID and admin subject. Preserve these inputs across
restarts. Do not use a display name or fabric index as the catalogue identity.
Use a private app-owned absolute database path. The journal adds namespaced tables
without changing host tables or `user_version`; the SQLite file is not encrypted.

The catalogue stores only node IDs and lifecycle state, not setup codes, IP
addresses, certificates or fabric keys. SDK credential storage remains separately
owned by the SDK/platform; the catalogue cannot reconstruct missing SDK keys.
Protect and recover both stores consistently. Adapter code does not log setup
inputs; the host must also audit/configure SDK diagnostics before distribution.

## Completion and recovery

1. Persist a `pending` attempt before invoking the SDK.
2. Require the SDK's successful device-attestation result. Never continue with
   `ignoreAttestationFailure=true`; failed attestation is cancelled.
3. Require successful commissioning completion for the expected node. PASE's
   `onPairingComplete(0)` is not sufficient.
4. Commit `verified` on the calling worker, outside the SDK callbacks, before
   returning success. Only these rows appear in `pairedNodeIds` and Dart inventory.

Failures remain ineligible for actions. Native failures block the binding until
process restart, retaining callback owners. SDK reads/commands and commissioning
share a nonblocking lease, so actions do not queue invisibly behind a long pairing.
The commissioning wait is bounded at 180 seconds; cancellation is asynchronous.
Do not invoke pairing on the UI or SDK callback thread.

The database has one exclusive catalogue owner. Reopen quarantines interrupted
`pending` attempts as `uncertain`; it never auto-promotes them because the SDK
may have completed an effect before the process died. A journal with an unresolved
in-process attempt refuses closure. Node IDs are not reused, even after failure or
revocation, so late callbacks cannot activate a replacement attempt.

`store.state(node)` exposes recovery state. Reconciliation of uncertain SDK/device
state is still a separate host workflow; blind retry or deletion is not recovery.
`store.revoke(node)` immediately removes local action eligibility but does not
claim remote fabric removal. Remote unpairing requires a separate verified SDK
operation. No automatic retry or remote deletion is performed here.

## Qualification gates

Rust tests exercise real SQLite transactions/reopen, quarantine, scope isolation,
capacity and host-schema preservation. JVM tests exercise callback ordering and
the success-commit gate without JNI or a real device. SDK sources compile against
the pinned AAR, and the combined Rust/JNI/SQLite bridge is built for Android ARM64.
These are separate checks, not an end-to-end physical-device test.

Before consumer enablement, qualify the real trust-root supply, persistent SDK
identity, JNI execution on Android, lifecycle/cancellation races, failures between
SDK completion and SQLite commit, credentials recovery, physical-device readback,
shrunk release packaging and store requirements. Add BLE/network provisioning and
setup UI separately. Windows commissioning is not implemented by this Android path.
