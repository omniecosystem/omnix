param(
    [string]$TargetDirectory = (Join-Path $PSScriptRoot '../../../rust/target'),
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '../../../build/knowledge-c-api/windows-x64')
)

$ErrorActionPreference = 'Stop'
$target = 'x86_64-pc-windows-msvc'
$previousPackaging = $env:OMNIX_CORE_LITERTLM_HOST_PACKAGING
try {
    $env:OMNIX_CORE_LITERTLM_HOST_PACKAGING = '1'
    & cargo +1.98.1 build --locked --release --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml') --target $target --target-dir $TargetDirectory
    if ($LASTEXITCODE -ne 0) { throw 'Omnix Knowledge C API build failed.' }
} finally {
    $env:OMNIX_CORE_LITERTLM_HOST_PACKAGING = $previousPackaging
}
$release = Join-Path $TargetDirectory "$target/release"
$cache = Join-Path $TargetDirectory 'embedding-runtime'
$embedding = & (Join-Path $PSScriptRoot 'resolve-windows-runtime.ps1') -RuntimeDirectory $release -CacheDirectory $cache
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
foreach ($binary in @('omnix_knowledge_c.dll', 'omnix_knowledge_c.dll.lib')) {
    Copy-Item -LiteralPath (Join-Path $release $binary) -Destination $OutputDirectory
}
Copy-Item -LiteralPath $embedding,(Join-Path $PSScriptRoot 'include/omnix_knowledge.h') -Destination $OutputDirectory
Write-Output (Resolve-Path -LiteralPath $OutputDirectory).Path
