# Windows Matter.js controller host

This adapter reconnects to an already commissioned Matter node. It does not
commission devices, bypass attestation, create a software light, install a
runtime, or change firewall settings.

## Bundle and API

Select `matter_backend: windows_controller` in the consuming application's
`omnix_nexus` hook configuration. Supply one verified bundle directory containing
`node.exe`, `live_controller.mjs`, `controller_session.mjs`, `inventory_session.mjs`,
`windows_interfaces.mjs`, and the physical `node_modules` dependency tree.
The staging tooling pins Node 24.19.0 x64 and Matter.js 0.17.9. No global Node
installation or package-manager store is used at execution time.

`OmnixMatterHost.openWindows` accepts that directory, an existing private fabric
directory, and a node ID/endpoint. The corresponding Android factory uses its
registered SDK owner. Both return the same Dart command surface:

```dart
await host.setOnOff(on: true);
final isOn = await host.readOnOff();
await host.close();
```

`OmnixMatterHost.listWindowsPairedNodes` lists saved pairings without opening a
connection to each device. Close an active host before listing: both operations
take an exclusive fabric lease. Returned IDs preserve their unsigned 64-bit
range as Dart `BigInt` values. Invalid or oversized catalogues fail rather than
silently dropping entries. The host limit is 128 nodes.

A saved pairing does not prove that a device is online, identify its endpoints,
or authorize an action. Android's general SDK adapter accepts a host-owned
verified-pairing catalogue and queries Descriptor attributes for endpoint
discovery; see [the Android host guide](../../android/HOST.md). The separate
Android test-device harness does not implement those catalogue queries.

The Rust adapter validates target IDs, holds an exclusive storage lock, bounds
framed messages, and enforces startup and command deadlines. The JavaScript host
accepts only the selected node/endpoint, increasing request IDs and known fields.
Readback uses a Matter Read, not the last command's requested value. A failed
command is not automatically retried: the device may already have acted.

## Fabric compatibility

Storage must belong to the Matter.js controller with environment ID
`rust-host-controller`. Merely supplying a nonempty directory does not make a
device available: the selected node must appear in its commissioned-node list.
Do not point this adapter at another application's credentials or reuse a
directory concurrently with another controller. Credentials remain private and
must not be packaged with the application or included in diagnostics.

## Qualification boundaries

The staging script prepares a developer qualification bundle, not a production
distribution. Runtime signature/hash verification is a host responsibility.
Shipping requires automatic artifact verification, dependency/license notices,
installer inclusion, clean-machine checks, credential/lifecycle recovery tests,
and physical-device interoperability testing. Pairing with verified attestation,
Windows endpoint discovery, Android pairing/persistence integration, discovery UX
and additional clusters are separate work.

Pure protocol tests run without SDK dependencies or network access:

```sh
node --test native/matterjs/controller_session.test.mjs native/matterjs/inventory_session.test.mjs
```

Passing these tests establishes framing and dispatch behavior, not real-device
interoperability or Matter certification.
