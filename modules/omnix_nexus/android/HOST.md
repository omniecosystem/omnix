# General Android SDK host

The sources in `src/main/java/xyz/omniecosystem/omnix/nexus` provide a reusable
host for an initialized official Matter SDK controller. This is separate from
the single-device, test-PAA qualification harness. It is not a consumer
provisioning implementation or a Flutter plugin.

The opt-in [verified LAN pairing journal](PAIRING.md) connects SDK completion to
an Omnix Storage SQLite catalogue. It does not replace the remaining consumer
onboarding and physical-device qualification gates.

## Ownership and setup

1. Apply [the Android app build helper](README.md), or add the Java sources,
   SDK AAR, runtime dependencies and `consumer-rules.pro` manually. Use Java 17
   and minSdk 26.
2. Declare `android.permission.INTERNET` for LAN traffic and handle any
   additional permissions for your Android target. Initialize the platform
   once with application-scoped ownership. Configure
   the controller's real vendor identity, persistent fabric and verified trust
   roots. These classes never select a test identity or bypass attestation.
3. Supply `MatterPairingCatalogue` backed by persisted, fabric-scoped verified
   pairings. Add entries only after verified commissioning; remove revoked
   entries before admitting more actions. Advertisements, arbitrary node IDs
   and model output are not proof of pairing. The adapter creates no second
   preferences database.
4. Construct `MatterSdkHost(new ChipMatterSdkAccess(controller), catalogue)`
   for an existing controller. From Kotlin or Java, call the host directly
   on a worker thread. Use `ChipMatterSdkAccess.createForCommissioning` for a
   new controller and [supply a fabric-scoped journal](PAIRING.md).
5. For Dart, register the host through `MatterHostRegistration.register` after loading the
   **same** Nexus bridge selected by FRB. The Android example shows the native
   registration declaration; do not load a second independent Rust owner.
   The Android JNI sources are in `native/` and are compiled into that bridge
   by the Nexus Dart package's `matter-android` feature.
6. For Dart, select `matter_backend: android_host` in the consuming app's Nexus hook
   configuration. Keep inventory and actions subject to local authorization.

The existing JVM command signatures are unchanged. New optional queries are:

```java
String[] hostListPairedNodes();
int[] hostOnOffEndpoints(String nodeId);
```

Older qualification owners without these methods fail explicitly on queries,
not with an apparently empty inventory. Minimal set/read registration remains
compatible.

## Dart usage

```dart
final nodes = await OmnixMatterHost.listAndroidPairedNodes();
for (final node in nodes) {
  final endpoints = await OmnixMatterHost.androidOnOffEndpoints(nodeId: node);
  // Present only returned On/Off endpoints as supported action targets.
}
```

Close an active frontend before querying: Rust admits one frontend lease.
Operational IDs retain their unsigned range as Dart `BigInt`; the SDK receives
the corresponding Java `long` bit pattern. Each action re-reads the catalogue.

Discovery reads the root Descriptor PartsList and each endpoint's ServerList,
selecting the On/Off server cluster. A successful empty result means no advertised
On/Off endpoints; a read failure is an error, not an empty result. Results are not
cached. Direct commands validate pairing and target range without repeating a
full Descriptor scan; unsupported endpoints fail through the SDK/device response.
Command acknowledgement remains separate from attribute readback.

## Bounds and lifetime

Catalogues are limited to 128 nodes, discovery to 32 non-root endpoints. Reserved
and duplicate IDs fail rather than being silently dropped. One serial worker
has a four-entry queue. SDK operations have a 90-second total deadline (connection
at most 60 seconds, each response at most 30); the host wait is 100 seconds.
Blocking JNI calls belong on FRB workers, never the UI or SDK callback thread.

Native failures poison the SDK binding. Timed-out callbacks and unreleased
pointers remain owned until process exit instead of being freed beneath pending
native work. Closing Rust detaches a frontend, not the SDK owner. Local catalogue
and target validation failures, and queue rejection, do not poison native state.

## Qualification

Hermetic JVM checks use a fake SDK/catalogue. The real adapter compiles against
the pinned SDK; the Rust JNI bridge is cross-checked for Android ARM64. These
checks do not establish physical-device interoperability, consumer onboarding,
permissions, shrinking rules, process recovery or store readiness. Pairing and
host persistence still need end-to-end integration and device qualification.
