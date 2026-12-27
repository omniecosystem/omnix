# Omnix module standard

**Every module should be understandable independently, installable independently, testable independently and valuable independently.**

Before adding or publishing a module, answer these questions in its README and demonstrate the answers with an independent consumer.

| Property | Required evidence |
| --- | --- |
| Understandable | State the problem, the smallest working example, the boundary with neighboring modules and who owns resources and data. |
| Installable | Install a pinned version in an empty project. Declare toolchain, native assets, platforms and optional dependencies. No private paths or sibling checkouts in public examples. |
| Testable | Run contracts in isolation, including failure and cleanup paths. Exercise real backends and record any skipped hardware or optional features. |
| Valuable | Show a task a developer outside OmniAsk can complete. Explain why this boundary earns its cost. Merge or retire a module if it cannot stand on its own. |

## Contributor review

- Trace a feature from the public binding to Rust using consistent names. Keep generated files reproducible. A change to a backend should have a predictable location.
- Keep application policy in the application. Optional engines must stay optional throughout the dependency graph.
- Document ownership, cancellation, persistence, compatibility and error semantics where relevant. Test the published inputs again from a fresh consumer.
- Review public exports, sample code, notices and archive contents. Treat a local path override as rehearsal evidence only.

## Example for a future Core runtime

A contributor adding ONNX should find the provider contract, a sibling implementation and a shared test suite. Keep model compatibility and routing separate from provider internals. Match model format and task, installed providers, hardware capabilities and caller constraints. Report why a candidate was selected or rejected. Never silently change an explicit selection. Test unsupported models and hardware alongside success cases. This is a design target, not a claim of ONNX support.

## Module or provider?

Name modules for stable capabilities. Name providers for the technology they
adapt. Use short directory names and reserve the Omnix prefix for published
crate and package names. A separate distribution artifact can deliver a
large runtime without creating a second public conversation API.

Keep LiteRT-LM and llama.cpp behind Core. Keep SQLite and Qdrant Edge under
Storage with distinct relational and vector contracts. Evaluate protocols
individually. A2A agent exchange and Matter device commissioning have different
users, security boundaries and test requirements. Split a protocol into a
package when an independent consumer, lifecycle and release process justify it.
