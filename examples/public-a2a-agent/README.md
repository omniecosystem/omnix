# Build a public A2A agent with Omnix Nexus

This standalone Rust example hosts a fictional bike shop’s public shipping and
returns policies. Replace the Agent Card fields and the `answer` function with
your own public information. The sample needs Rust 1.98.1 or newer and a native
linker. It uses a deterministic reply so you can test hosting without a model,
API key, or database.

## Install the published starter

```sh
cargo install --git https://github.com/omniecosystem/omnix --tag nexus-v0.1.0 --locked omnix-public-a2a-agent
omnix-public-a2a-agent
```

This installs the reference server. To change its skill and deploy your own
agent, download the editable starter from the
[Nexus A2A SDK release](https://github.com/omniecosystem/omnix/releases/tag/nexus-v0.1.0)
or use this example from the release tag. Build the starter with Cargo.

## Run from the repository

From the Omnix repository root:

```sh
cargo run --locked --manifest-path examples/public-a2a-agent/Cargo.toml
```

In another terminal:

```sh
curl -fsS http://127.0.0.1:8080/.well-known/agent-card.json
```

Send an A2A 1.0 JSON-RPC request using the card’s advertised endpoint:

```sh
curl -fsS http://127.0.0.1:8080/a2a \
  -H 'Content-Type: application/json' \
  -H 'A2A-Version: 1.0' \
  -d '{"jsonrpc":"2.0","id":"shipping","method":"SendMessage","params":{"message":{"messageId":"shipping-1","role":"ROLE_USER","parts":[{"text":"How long does shipping take?"}]}}}'
```

Expect `result.message.parts[0].text` to contain “Standard shipping takes 3–5
business days.” The command uses POSIX shell quoting. In PowerShell, send the
same JSON with `Invoke-RestMethod -Method Post -ContentType application/json`,
or pass a JSON file to `curl.exe` with `--data-binary '@request.json'`.

## Deploy behind HTTPS

The commands below use the Omnix checkout. From the extracted starter ZIP, run
`cargo build --release --locked` in the starter directory and use the
executable in `target/release`.

1. Build on a Linux hosting machine or in your build pipeline with
   `cargo build --release --locked --manifest-path examples/public-a2a-agent/Cargo.toml`.
   The binary is `examples/public-a2a-agent/target/release/omnix-public-a2a-agent`
   unless you override the target directory. Use a native build for your host's
   target.
2. Point a public hostname you control at the host. Run the binary as an
   unprivileged service, keeping the application port on loopback. Set
   `AGENT_PUBLIC_ORIGIN` to your public HTTPS origin and `AGENT_BIND` to
   `127.0.0.1:8080`:

   ```sh
   AGENT_BIND=127.0.0.1:8080 AGENT_PUBLIC_ORIGIN=https://agent.example.com \
     examples/public-a2a-agent/target/release/omnix-public-a2a-agent
   ```

3. Terminate HTTPS at your host or reverse proxy. With [Caddy](https://caddyserver.com/docs/quick-starts/reverse-proxy),
   point the hostname at the server, allow public ports 80 and 443, and add:

   ```caddy
   agent.example.com {
       reverse_proxy 127.0.0.1:8080
   }
   ```

   Use your hosting platform's process supervisor and ingress rate limits.
   If your handler uses metered inference, set an ingress quota before sharing
   the endpoint. Keep the handler's data access limited to public sources.
4. From a separate network, repeat both curl requests against
   `https://agent.example.com`. Check that the card advertises
   `https://agent.example.com/a2a` with binding `JSONRPC` and version `1.0`,
   and that the A2A request succeeds without credentials.

## Submit to Omnixus

In the [Omnixus Console](https://omnixus.omniecosystem.xyz/console), submit
`https://agent.example.com/.well-known/agent-card.json` using your pilot
publisher account. Add the TXT record shown in the Console, verify the hostname,
and submit for review. Keep the card and endpoint on the same verified hostname.
The deployed agent can also be contacted directly by any compatible A2A client.

## Integrate into another Rust project

Use the versioned Rust SDK through the release tag.

```toml
[dependencies]
omnix-nexus = { git = "https://github.com/omniecosystem/omnix", tag = "nexus-v0.1.0", default-features = false, features = ["a2a"] }
```

Nexus exposes `a2a::public::public_text_router`. You supply the Agent Card
metadata, the version of your agent, and an async function from question text to answer text. Mount the
router at the root of your Axum application. This public profile handles one
text part per `SendMessage` and returns a standalone message without storing
tasks or history. A host that needs streaming, authentication, or durable
tasks should design that surface separately.