# Omnix Knowledge for Rust

This example replaces two documents, reopens an embedded Qdrant index, and
returns the most relevant passage with its source. A deterministic fixture
tests the storage and retrieval contract without downloading a model. For
arbitrary text, supply your embedding provider or use the
[Windows x64 SDK example with EmbeddingGemma 2](../../tool/sdk/KNOWLEDGE-WINDOWS.md).

## Run

From the Omnix repository root with Rust 1.98.1:

```powershell
$index = Join-Path $env:TEMP ('omnix-knowledge-rust-' + [guid]::NewGuid())
cargo run --locked --manifest-path examples/knowledge-rust/Cargo.toml -- $index
```

Expected result:

```text
Copper Dock / page 1: The handover is due on 18 March.
```

To integrate Knowledge in a separate Cargo project, pin the published tag:

```toml
[dependencies]
omnix-knowledge = { git = "https://github.com/omniecosystem/omnix", tag = "knowledge-v0.1.0", default-features = false, features = ["qdrant"] }
```

Implement `Embedder` with the compatible model and profile you want to use.
Document and query embeddings may use different task conventions within that
same profile. The app chooses `PublicOnly` for public-facing results and can
use `LocalAll` for trusted local queries. Use the document ID to replace or
remove all chunks belonging to a document.

## Serve a public document over A2A

On Windows x64, use the verified runtime and model from the
[Windows quickstart](../../tool/sdk/KNOWLEDGE-WINDOWS.md). From the repository
root, set `$runtime` and `$model` to their absolute paths and choose a UTF-8
text file you want to share publicly:

```powershell
$env:OMNIX_CORE_LITERTLM_HOST_PACKAGING = '1'
cargo run --locked --manifest-path examples/knowledge-rust/Cargo.toml --features public-agent --bin public_documents -- $runtime $model 'C:\public\shipping-policy.txt'
```

The sample creates a temporary index from that file alone and returns an
attributed passage. It accepts text over A2A at `http://127.0.0.1:8080/a2a`.
Use the [Nexus quickstart](../public-a2a-agent/README.md#run-from-the-repository)
for the Agent Card and request commands. If you expose the service through
HTTPS, set `AGENT_PUBLIC_ORIGIN` to the HTTPS origin your clients will use.
