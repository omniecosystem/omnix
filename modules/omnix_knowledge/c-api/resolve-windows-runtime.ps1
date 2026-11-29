param(
    [Parameter(Mandatory)][string]$RuntimeDirectory,
    [Parameter(Mandatory)][string]$CacheDirectory
)

$ErrorActionPreference = 'Stop'
$runtimeHash = 'C6421334F409A5B4B50B32E7925D6EB9D7E62245D00A6B01A7541596C8A1A1E3'
$runtime = Join-Path $RuntimeDirectory 'litert-lm.dll'
if ((Test-Path -LiteralPath $runtime -PathType Leaf) -and (Get-FileHash -LiteralPath $runtime).Hash -eq $runtimeHash) {
    return (Resolve-Path -LiteralPath $runtime).Path
}

New-Item -ItemType Directory -Path $CacheDirectory -Force | Out-Null
$runtime = Join-Path $CacheDirectory 'litert-lm.dll'
if (!(Test-Path -LiteralPath $runtime -PathType Leaf) -or (Get-FileHash -LiteralPath $runtime).Hash -ne $runtimeHash) {
    # Same pinned Windows artifact as Omnix Core's embedding_engine bundle.
    $wheel = Join-Path $CacheDirectory 'litert-lm-api-0.18.0.whl'
    Invoke-WebRequest -Uri 'https://files.pythonhosted.org/packages/2e/a4/842c858a90aac25a2ae6e4744197b22764a38fb35e45b15cf9c3b7570656/litert_lm_api-0.18.0-py3-none-win_amd64.whl' -OutFile $wheel
    if ((Get-FileHash -LiteralPath $wheel).Hash -ne 'EB02DC5D0FC6A894A664CFCC63E3AAF3100973BA2C9A6A7EEBF4DF8749A01038') {
        throw 'The Omnix embedding runtime download failed verification.'
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $wheel).Path)
    try {
        $entry = $archive.GetEntry('litert_lm/litert-lm.dll')
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $runtime, $true)
    } finally { $archive.Dispose() }
    if ((Get-FileHash -LiteralPath $runtime).Hash -ne $runtimeHash) {
        throw 'The extracted Omnix embedding runtime failed verification.'
    }
}
return (Resolve-Path -LiteralPath $runtime).Path
