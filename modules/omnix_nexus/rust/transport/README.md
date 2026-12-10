# Nexus transport over Iroh

This Rust crate carries the same paired A2A traffic as OmniAsk’s away-access
flow. Iroh connects the endpoints. The receiving host checks the bound Iroh
identity, and the A2A receiver verifies the signed request and applies its
grants. The tunnel preserves the paired HTTPS origin, certificate validation
and signed audience.

## Run two peers locally

Use Rust 1.98.1 with the platform’s native linker. From the repository root:

```sh
cargo +1.98.1 test --locked --manifest-path modules/omnix_nexus/rust/transport/Cargo.toml --test a2a_world streams_paired_a2a_with_relays_disabled -- --nocapture
```

The walkthrough starts two distinct Iroh endpoints and a loopback HTTPS A2A
receiver. It approves a disposable caller, verifies the caller’s signed endpoint
binding, and prints two streamed deltas and the final answer, `Hello World`.
It then verifies denial for a wrong TLS hostname, an unknown caller and revoked
access. The answer is scripted, so the example needs no model, app or account.

Replace the test name with `streams_paired_a2a_over_forced_relay` to run the same
exchange through an isolated relay with direct paths disabled. Only that test
fixture accepts its disposable relay certificate. The A2A client validates the
pinned fixture certificate in both modes.

## Embed the transport

- On the receiver, run your A2A HTTPS listener on loopback and forward approved
  Iroh connections to it with `IrohTransport::serve_local`. Supply an up-to-date
  check against your host’s endpoint grants.
- On the caller, use `IrohTransport::local_tunnel` with the approved endpoint
  route. Pass the returned socket address to
  `stream_text_via_local_tunnel` along with the paired HTTPS origin and CA.
- Bind the Iroh endpoint to an already-approved Nexus identity using
  `BindingChallenge`. The host supplies the authenticated provisioning channel,
  private key storage, live grants and relay configuration.

The `paired_world` example also ships as a client probe for an already-configured
OmniAsk-compatible host. Its arguments are a disposable paired identity
directory, the receiver’s local HTTPS origin, the paired public CA file and the
question. The probe enrolls over the local network before sending the A2A
request through Iroh. The Windows host sidecar expects its parent application to
own the HTTPS listeners, credentials and lifecycle.

This crate is available from source on native platforms. The Core SDK archives
cover inference. The local walkthrough exercises transport and authorization.
Physical-device interoperability and relay operation across separate networks
depend on the host integration and deployment.