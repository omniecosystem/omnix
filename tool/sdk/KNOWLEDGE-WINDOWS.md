# Omnix Knowledge Windows x64 SDK

Index UTF-8 documents locally and retrieve passages with source attribution.
The archive includes the C header and library, the pinned LiteRT-LM 0.18
embedding DLL, notices and an editable C example. Windows x64 and the MSVC
x64 C toolchain are required to build the example. The resulting application
uses the Windows Visual C++ runtime. The C example builds without Rust and
only needs an embedding model.

## Get the embedding model

Download `embeddinggemma-2-740m.litertlm` from the pinned
[EmbeddingGemma 2 distribution](https://huggingface.co/litert-community/embeddinggemma-2-740m-litert-lm/blob/24d962e906c7d332c6428e71c9676855024569e2/embeddinggemma-2-740m.litertlm).
Follow its model terms. Verify SHA-256 against `SDK.json`. Keep the model in a
writable location because the runtime may cache data alongside it.

```powershell
$model = (Resolve-Path 'C:\models\embeddinggemma-2-740m.litertlm').Path
$metadata = Get-Content .\SDK.json -Raw | ConvertFrom-Json
if ((Get-FileHash -Algorithm SHA256 $model).Hash -ne $metadata.modelSha256) {
    throw 'Embedding model failed SHA-256 verification.'
}
```

## Run the clean consumer

Open an **x64 Native Tools Command Prompt** for Visual Studio, start PowerShell,
and change into the extracted SDK directory. Build and run:

```powershell
cl /nologo /W4 /utf-8 /I.\include .\example\document_search.c .\lib\omnix_knowledge_c.dll.lib /Fe:bin\knowledge-demo.exe
if ($LASTEXITCODE -ne 0) { throw 'Example compilation failed.' }

$runtime = (Resolve-Path .\bin\litert-lm.dll).Path
$index = Join-Path $env:TEMP ('omnix-knowledge-example-' + [guid]::NewGuid())
.\bin\knowledge-demo.exe $runtime $model $index seed
if ($LASTEXITCODE -ne 0) { throw 'Example indexing failed.' }
.\bin\knowledge-demo.exe $runtime $model $index verify
if ($LASTEXITCODE -ne 0) { throw 'Example verification failed.' }
```

The first process indexes three sample documents. The second verifies restart,
a cancelled replacement, stale-chunk cleanup, source attribution, visibility
and deletion. It prints a result beginning with `Copper Dock / page 1` and a
success line. With the runtime and model already available, indexing and search
can run offline.

For your own documents, use a stable document ID and pass normalized UTF-8 text.
The SDK handles chunking and retrieval. Your application chooses how to extract
PDF or DOCX content and controls the index directory and access policy.

- Use `omnix_knowledge_index_replace_document` to replace all chunks for a
  document. Cancellation before commit leaves the previous version intact.
- Use `omnix_knowledge_index_remove_document` to remove one document. If a
  process stops during a committed change, reopen the index before searching.
- Keep the same embedding profile for a given directory. Reindex into a new
  directory to change models. The archive stores index contents locally without
  encryption.
