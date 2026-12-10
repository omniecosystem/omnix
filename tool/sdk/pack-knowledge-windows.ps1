# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
param(
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string]$CargoTargetDirectory
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $output) { throw 'Choose a new Knowledge SDK output directory.' }

$knowledge = Join-Path $root 'modules/omnix_knowledge/c-api'
$manifest = Join-Path $knowledge 'Cargo.toml'
$version = [regex]::Match((Get-Content -LiteralPath $manifest -Raw), '(?m)^version = "([0-9]+\.[0-9]+\.[0-9]+)"').Groups[1].Value
if (!$version) { throw 'Unable to determine the Knowledge SDK version.' }
$target = 'x86_64-pc-windows-msvc'
$stage = Join-Path $output 'stage'
$cargoTarget = if ($CargoTargetDirectory) { [IO.Path]::GetFullPath($CargoTargetDirectory) } else { Join-Path $output 'cargo' }
$commit = & git -C $root rev-parse HEAD
if ($LASTEXITCODE -ne 0) { throw 'Cannot identify the SDK source commit.' }
$bins = Join-Path $output 'native'
& (Join-Path $knowledge 'build-windows.ps1') -TargetDirectory $cargoTarget -OutputDirectory $bins | Out-Null
foreach ($folder in @('bin','lib','include','example','licenses/litert-lm')) {
    New-Item -ItemType Directory -Path (Join-Path $stage $folder) -Force | Out-Null
}
Copy-Item -LiteralPath (Join-Path $bins 'omnix_knowledge_c.dll'),(Join-Path $bins 'litert-lm.dll') -Destination (Join-Path $stage 'bin')
Copy-Item -LiteralPath (Join-Path $bins 'omnix_knowledge_c.dll.lib') -Destination (Join-Path $stage 'lib')
Copy-Item -LiteralPath (Join-Path $bins 'omnix_knowledge.h') -Destination (Join-Path $stage 'include')
Copy-Item -LiteralPath (Join-Path $knowledge 'examples/document_search.c') -Destination (Join-Path $stage 'example')
Copy-Item -LiteralPath (Join-Path $root 'LICENSE'),(Join-Path $PSScriptRoot 'LICENSE.rust-mit') -Destination $stage
Copy-Item -LiteralPath (Join-Path $root 'modules/omnix_core/rust/backend/vendor/litertlm_embedding/LICENSE') -Destination (Join-Path $stage 'licenses/litert-lm')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'KNOWLEDGE-WINDOWS.md') -Destination (Join-Path $stage 'README.md')
& (Join-Path $PSScriptRoot 'write-notices.ps1') -Manifest $manifest -Target $target -Destination (Join-Path $stage 'licenses')
@{
    version = $version
    sourceCommit = $commit
    target = $target
    embeddingRuntime = 'LiteRT-LM 0.18.0'
    model = 'embeddinggemma-2-740m.litertlm'
    modelSha256 = 'e7a8a2204b91e0f96e92960e84a09a89212e1633dcb7575a9bf3378b4df77f4c'
} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $stage 'SDK.json') -Encoding utf8
$archive = Join-Path $output "omnix-knowledge-$version-windows-x64.zip"
& tar -a -cf $archive -C $stage .
if ($LASTEXITCODE -ne 0) { throw 'Windows Knowledge SDK packaging failed.' }
$hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $(Split-Path -Leaf $archive)" | Set-Content -LiteralPath "$archive.sha256" -Encoding ascii
$archive