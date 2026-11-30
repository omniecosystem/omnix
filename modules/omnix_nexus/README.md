# Omnix Nexus

Connect local capabilities to other systems through authenticated A2A exchanges
and experimental Matter controller adapters. Nexus is independently usable:
it does not require Omnix Core, Storage, an inference model or OmniAsk.

The reusable Rust crate is in `rust/backend`. The [Dart package](dart-api/) owns
its FRB bridge and requires the Flutter SDK. Android Matter integration lives
under [`android/`](android/README.md).

## Select protocols

Choose at least one protocol in the consuming application's build configuration:

```yaml
hooks:
  user_defines:
    omnix_nexus:
      protocols: [a2a]
```

Use `[matter]` or `[a2a, matter]` for the experimental Matter surface.
Selecting A2A does not include Matter, and selecting Matter does not include A2A.
Rust consumers select backend Cargo features explicitly with empty defaults.

| Host | A2A opt-in | Matter opt-in |
| --- | --- | --- |
| Native Android | Build [Omnix Kotlin JNI](../../kotlin/README.md) with `nexus-android-jni` for paired requests, including streaming. | Apply the [Gradle host helper](android/README.md) and supply the pinned Android SDK. Kotlin and Java call the host directly. |
| Rust, including native Windows hosts | Enable `a2a` on the [Nexus backend](rust/backend/README.md) for client and receiver APIs. | Select a supported [Matter backend](#matter) and stage its native dependencies. |
| Flutter | Select `a2a` in the Nexus build hook. | Select `matter` and configure the specific host backend. |

OmniAsk supplies its own Nexus screen, QR pairing UX, route selection and
app-specific permissions. Omnix exposes the protocol and host APIs for other
applications to compose into their own experience.

The Dart build hook compiles the simulator backend in debug mode to limit build
cost. A2A and platform-host-only selections use a release native build. The
simulator profile is for development tests, not production device onboarding.

## A2A

The current A2A interface supports paired public-knowledge requests. Your host
supplies an asynchronous answer callback and controls retrieval, document
visibility and presentation. Nexus validates peer proofs and public grants
before invoking the callback; an empty answer denies the request.

Identity directories retain persistent keys and peer grants. Keep them in
private storage and manage pairing and revocation through the public node API.
Restoring an identity does not grant access to additional local capabilities.

The built-in listener binds to loopback. Your host supplies a reachable HTTPS
origin and the network route for remote peers. No account or particular relay
provider is required. Loopback authentication tests do not establish public
internet reachability, NAT traversal or background-service availability.

Independent systems can use Nexus without the rest of Omnix or implement A2A
directly.

## Matter

Matter integrations are experimental and have distinct execution paths:

| Integration | Configuration and requirements |
| --- | --- |
| Rust Matter adapter | The `matter` feature selects the experimental rs-matter path for simulator use. |
| Android SDK host | Use the Java host directly, or select `matter_backend: android_host` in Dart, register the retained Java SDK owner and attach through `OmnixMatterHost.openAndroid`. |
| Windows software-device host | Select `matter_backend: windows_qualification` and supply the separately staged Node/Matter.js bundle. This path is for disposable software-device tests. |
| Windows reconnect host | Select `matter_backend: windows_controller` and call `OmnixMatterHost.openWindows` with a verified portable bundle, an existing private controller fabric, and an authorized node/endpoint. This path never commissions or creates a software device. |
| Native C++ backend | The Rust `matter-cpp` feature loads the Omnix C wrapper around the official Matter SDK; native SDK/wrapper builds are separate prerequisites. |

The Android host uses the Java/native Matter SDK, not Matter.js. A protocol
selection does not automatically bundle the Android SDK, Node.js or a native
C++ runtime. These adapters are not interchangeable packaging profiles.

Software-light commissioning, command/readback and reconnect tests provide
integration examples, not certification for arbitrary consumer devices.
Production smart-home distribution and cross-platform controller parity are
not currently available.

The Windows reconnect and Android host expose the same `setOnOff`, `readOnOff`
and `close` operations. Command acknowledgement is separate from attribute
readback. Platform-specific setup remains explicit; neither factory silently
switches backends. See [the Windows host contract](native/matterjs/README.md)
for bundle contents, fabric compatibility and remaining qualification gates.

Windows callers can enumerate saved pairings with
`OmnixMatterHost.listWindowsPairedNodes` before selecting a target. Listing does
not contact devices or imply that they are reachable. The
[general Android SDK host](android/HOST.md) accepts a host-owned verified-pairing
catalogue and discovers On/Off endpoints through Descriptor reads. The existing
Android test-device harness remains separate. Pairing integration, host
persistence and device qualification are still required for consumer onboarding.

The opt-in [Android LAN commissioning journal](android/PAIRING.md) gates catalogue
activation on verified SDK attestation and commissioning completion. It uses
Omnix Storage SQLite for durable lifecycle records; SDK fabric credentials remain
separate. It does not provide BLE provisioning or a consumer onboarding screen.

## Host responsibilities

Your application owns networking, OS permissions, user consent, private identity
storage and lifecycle integration. Device credentials and access grants are
sensitive. Do not expose a listener or allow remote actions solely because a
peer supplied an address or natural-language request.

Browser-native identity and listeners are not supported by these native
adapters.

## Development

Run from `modules/omnix_nexus/`:

```sh
cargo test --manifest-path rust/Cargo.toml --workspace --features a2a
cd dart-api
flutter pub get
cargo test --manifest-path rust/Cargo.toml --features a2a
```

The standalone Flutter host is in `dart-api/example/`. Its README describes its
configuration. Native loopback tests have been exercised on Windows and Android.
Use isolated identities and software devices when testing integrations.

Applications import `omnix_nexus.dart`; generated bridge types remain internal.
Only maintainers changing bridge declarations need to regenerate bindings.
The package is a source-only developer preview.
