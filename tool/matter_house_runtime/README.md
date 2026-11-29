# Matter House official-device runtime

Build the official Linux C++ lighting example in an existing Ubuntu/WSL SDK
workspace. This is developer test infrastructure, not a runtime dependency of
OmniAsk on Android or Windows. No Docker daemon is required.

```powershell
wsl -d Ubuntu --exec bash /mnt/c/dev/omni/omnix/tool/matter_house_runtime/build_light.sh /home/user/omnix-build/matter-android-sdk /home/user/omnix-build/matter-house/light
```

Supply paths appropriate to the host. The script checks the SDK revision and
activates its existing cached environment. It does not install packages, fetch
submodules, reset source changes, launch devices or alter firewall/networking.
Missing prerequisites fail explicitly and may need an internet connection to
prepare. GN/Ninja can invoke upstream dependency generators; an offline build
must be verified rather than assumed from a successful environment activation.

The initial target has no BLE, Wi-Fi/Thread provisioning or ImGui dependency.
It represents an already-networked light, not a Wi-Fi/Thread onboarding test.
Each later running device needs separate persistent test storage, identifiers,
ports and lifecycle ownership. No production fabric or consumer app storage
should be reused.

The stock SDK also has factory/configuration/counter files in shared default
locations, separate from the file selected by `--KVS`. Distinct KVS paths alone
do not isolate multiple virtual devices. Do not start several copies until the
launcher isolates all of these files. Building or checking `--help` does not
qualify multi-device identity or persistent state.

## Networking

WSL's default internal NAT is separate from the router or smartphone providing
the laptop's network. An offline Wi-Fi router can carry local Matter traffic;
internet access is not required for local commands after setup. The router must
allow client-to-client traffic and usable IPv6/multicast. Avoid guest/client
isolation and do not disable firewall protection to force connectivity.

Evaluate WSL mirrored networking and narrow inbound rules before phone-to-WSL
testing. A successful localhost command does not establish LAN discovery.
Changing WSL networking can require restarting WSL and interrupt other workloads;
do not apply these settings implicitly from a build script.

## Qualification boundary

Build, runtime startup, local protocol readback, cross-device LAN control and
physical-device interoperability are separate checks. Test credentials remain
test-only. No real-device certification or production onboarding is implied.

An optional Linux startup check uses installed Bubblewrap and user namespaces:

```powershell
wsl -d Ubuntu --exec bash /mnt/c/dev/omni/omnix/tool/matter_house_runtime/smoke_light.sh /home/user/omnix-build/matter-house/light/chip-lighting-app
```

It runs for 12 seconds with a read-only host filesystem, an ephemeral private
`/tmp`, and a separate network namespace containing only loopback. Namespace
root is not host root. No installation, firewall change or LAN listener is
created. Private diagnostics are retained; fixture device state is ephemeral.
This does not test persistent identities, pairing or remote control.

### Host build check: 2026-10-24

- Official SDK revision: `0fa0eb338e20dad90b269149581c693a970a03cc`.
- Ubuntu x86-64 build completed all 685 Ninja steps, reusing the cached SDK
  environment without additional package installation or submodule fetching.
- Binary: 2,907,904 bytes; build directory approximately 111 MiB.
- SHA-256: `a0a2e0585924de2d67df0a72d2c2dcb2f5c940a414552fde71e9cbf5ad2b69f8`.
- Dynamic library dependencies resolved on the build host; sandboxed `--help`
  executed successfully.
- The isolated startup check reached `Server Listening`, the commissioning
  advertisement and the event loop, then was stopped by its timeout.
- No Docker image/volume, existing Android output, consumer app data or host
  networking configuration was modified. This is not a clean-machine audit.

The Flutter Matter House UI, per-device persistent-state isolation and LAN
qualification remain pending. The current build is not yet a consumer launch flow.
