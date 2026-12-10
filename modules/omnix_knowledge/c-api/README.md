# Omnix Knowledge C API

The Windows x64 SDK provides local semantic search over UTF-8 text.
Get the [published archive](https://github.com/omniecosystem/omnix/releases/tag/knowledge-v0.1.0)
and follow the [Windows quickstart](../../../tool/sdk/KNOWLEDGE-WINDOWS.md)
to run the example without a Rust toolchain.
It composes the Omnix Core LiteRT-LM embedding engine, Omnix Knowledge
chunking and retrieval, and Omnix Storage's embedded Qdrant index.

From the Omnix root, build the SDK with the Rust MSVC toolchain and Visual
Studio C++ build tools:

```powershell
.\modules\omnix_knowledge\c-api\build-windows.ps1
```

The output in `build/knowledge-c-api/windows-x64` contains the C header,
MSVC import library, Knowledge DLL, and verified LiteRT-LM embedding DLL.
An app using those binaries only needs a C-compatible FFI and the matching
EmbeddingGemma 2 model artifact. The SDK build does not download model weights.

Call `omnix_knowledge_encoder_open` with absolute paths to the embedding DLL
and model, then open an index by its absolute storage directory. Pass text,
stable IDs, and source metadata to `omnix_knowledge_index_add` and flush after
successful writes. Reopen the same index with the same embedding profile
and call `omnix_knowledge_index_search` to receive attributed matches.
Use `omnix_knowledge_index_replace_document` and
`omnix_knowledge_index_remove_document` for recoverable document-wide changes.
These calls flush their changes before returning success.
The host owns document extraction, library membership, and authorization to
search private records. Read the header for lifetime and cancellation rules.

From a Visual Studio x64 developer shell, the C example can be built and
run without Cargo using the SDK binaries:

```powershell
Set-Location .\build\knowledge-c-api\windows-x64
cl /nologo /I. ..\..\..\modules\omnix_knowledge\c-api\examples\smoke.c omnix_knowledge_c.dll.lib
.\smoke.exe (Resolve-Path .\litert-lm.dll).Path 'C:\models\embeddinggemma-2-740m.litertlm' (Join-Path (Get-Location) 'smoke-index')
```

Use a new test index directory for the example. For runtime notices, see
[Omnix Core third-party notices](../../omnix_core/THIRD_PARTY_NOTICES.md).
