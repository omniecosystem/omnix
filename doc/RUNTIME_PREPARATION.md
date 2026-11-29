# Conversation preparation

Model loading and first-inference preparation are separate operations. A loaded
model may still need to prepare execution graphs and process the conversation's
initial instructions and tool declarations before producing its first answer.

## LiteRT-LM preface prefill

Rust consumers can request preface prefill when configuring the provider:

```rust,ignore
let provider = provider.with_prefill_on_init(true)?;
```

The root Dart API exposes the same request through
`OmnixLiteRtLmOptions(prefillOnInit: true)` when opening an Omnix instance.
The default is `false` for compatibility with existing native distributions.
An explicit request fails with `prefill-on-init-unsupported:litertlm` when the
native library does not export the required C extension. There is no silent
fallback to deferred prefill.

The extension forwards configuration to LiteRT-LM's
`ConversationConfig::Builder::SetPrefillPrefaceOnInit`. It processes the actual
conversation preface during creation. It does not send a synthetic user message,
generate an answer, or execute host tools. Subsequent requests reuse the native
conversation's prepared state.

This moves some first-turn work into conversation initialization. It does not
guarantee that every decoding path or media encoder has been exercised, nor does
it eliminate the cost of processing the user's new input or generating tokens.

## Native distribution requirements

`tool/patches/litertlm-prefill-on-init.patch` adds the C setter to the pinned
Android LiteRT-LM v0.18.0 sources. Apply it to that exact source revision before
using `tool/build_litertlm_android.sh` with the optional `--prefill-on-init`
argument. The build rejects source changes outside the reviewed patch.
Packaging retains the patch alongside the upstream revision and verifies the
new exported symbol. A source patch alone does not update an application's
bundled runtime: its native archive must be rebuilt and verified separately.

The existing Windows v0.17.1 distribution does not expose this extension.
Prefill-on-initialization is a LiteRT-LM-specific configuration; no equivalent
support is implied for llama.cpp or other targets.

## Speculative decoding (MTP)

`LiteRtLmProvider::with_speculative_decoding(Some(true))` requests native MTP.
The root Dart equivalent is `OmnixLiteRtLmOptions(speculativeDecoding: true)`.
Omitting the setting preserves native defaults; `false` explicitly disables it.
This is a LiteRT-LM-specific setting, not a universal runtime capability.

Explicit settings require the compatible native setter and model-inspection
exports. Enabling MTP also requires the model's native capability metadata to
declare speculative-decoding support. Unsupported runtimes or models return
`speculative-decoding-unsupported:litertlm` or
`speculative-decoding-model-unsupported`; they do not silently run without MTP.
Declaration is checked before engine creation, while native creation still
validates whether the drafter and target model can execute together.

MTP can increase initialization latency and memory use. Measure representative
workloads with and without it; a speedup is not guaranteed on every device.
It does not authorize tools, change host approvals, or execute a warmup turn.

## Initialization diagnostics

Rust's `with_initialization_diagnostics(true)` and Dart's
`initializationDiagnostics: true` emit stage timings through the host-configured
Rust logging subscriber. Diagnostics are disabled by default and include no
model paths, prompts or tool arguments. `model-inspection` measures the optional
MTP metadata check; `engine-create` includes native model/encoder preparation;
`conversation-create` includes native conversation construction, constraints and
preface prefill when enabled. The last two are aggregate native stages, not
independent measurements of each internal operation.

## Native decode diagnostics

Rust's `with_performance_diagnostics(true)` and Dart's
`performanceDiagnostics: true` opt into native LiteRT-LM benchmark collection.
This requires compatible native exports and does not enable forced-token
benchmark workloads. Normal stop tokens, output budgets, streaming, tool
validation and cancellation remain in effect.

After each successful native model generation, `[Omnix][perf]` records report
the latest SDK decode-turn index, native decoded-token count and native decode
tokens/second. An agent request can contain several model generations and
therefore several records. Counts can include non-visible generated content;
they are not character-based estimates or conversation-context accounting.
Invalid/missing measurements are explicitly unavailable rather than zero.
Cancelled or failed generations do not report successful measurements.

Native decode throughput is distinct from user-visible first-text and total
request latency. Report both when comparing configurations. This diagnostic
path does not measure drafter acceptance, peak memory or energy use.

## Host startup behavior

LiteRT-LM restores and native conversation-setting changes prepare the selected
conversation before acknowledging completion. Replay uses recorded context; it
does not generate an answer or execute historical tools. Hosts should await
these operations during conversation selection or settings changes, not defer
them until Send. The loaded model is retained. Only one conversation can be
native-resident per engine, so switching away can still require preparation
when selecting it again. The next user prompt still needs its own prefill.

Applications can keep prompt composition independent of native preparation.
Display a submitted request immediately, wait for the native preparation future,
and only then submit the request. Initialization failures must complete the
waiting request with an error rather than leave an indefinite loading indicator.
