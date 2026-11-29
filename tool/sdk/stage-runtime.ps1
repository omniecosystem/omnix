# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
param(
    [Parameter(Mandatory)][ValidateSet('windows-x64', 'android-arm64')][string]$Platform,
    [Parameter(Mandatory)][string]$Destination,
    [string]$Archive,
    [string]$CacheDirectory
)

$ErrorActionPreference = 'Stop'

if ($Platform -eq 'windows-x64') {
    $digest = 'e505e247b07313c05bbc957b7c33c82f6adb6c6c78eecae03a590319c7d049e2'
    $libraries = @('./LiteRtLm.dll', './libLiteRt.dll', './libGemmaModelConstraintProvider.dll')
    $downloadUrl = 'https://github.com/DenisovAV/flutter_edge_ai/releases/download/native-v0.17.1-a/litertlm-windows_x86_64.tar.gz'
} else {
    $digest = '0316b0e6f7d6fa4e9d504568b437584c29b4bf33fe6a791060fa7d0eac898b98'
    $libraries = @(
        './lib/arm64-v8a/liblitert-lm.so',
        './lib/arm64-v8a/libGemmaModelConstraintProvider.so',
        './lib/arm64-v8a/libLiteRtOpenClAccelerator.so',
        './lib/arm64-v8a/libLiteRtTopKOpenClSampler.so'
    )
    if (!$Archive) { throw 'Pass the pinned Android OpenCL rewind archive with -Archive.' }
}

$temporaryArchive = $null
$cachedArchive = $null
if (!$Archive -and $CacheDirectory) {
    $cache = [IO.Path]::GetFullPath($CacheDirectory)
    New-Item -ItemType Directory -Force -Path $cache | Out-Null
    $cachedArchive = Join-Path $cache "$Platform-$digest.tar.gz"
    if ((Test-Path -LiteralPath $cachedArchive -PathType Leaf) -and
        (Get-FileHash -LiteralPath $cachedArchive -Algorithm SHA256).Hash -eq $digest) {
        $Archive = $cachedArchive
    }
}
try {
    if ($Archive) {
        $Archive = (Resolve-Path -LiteralPath $Archive).Path
    } else {
        $downloadDirectory = if ($cachedArchive) { $cache } else { [IO.Path]::GetTempPath() }
        $temporaryArchive = Join-Path $downloadDirectory ("omnix-runtime-" + [guid]::NewGuid() + ".tar.gz")
        Invoke-WebRequest -Uri $downloadUrl -OutFile $temporaryArchive -TimeoutSec 300
        $Archive = $temporaryArchive
    }
    if ((Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash -ne $digest) {
        throw "Archive SHA-256 does not match the pinned $Platform runtime."
    }

    if ($temporaryArchive -and $cachedArchive) {
        [IO.File]::Move($temporaryArchive, $cachedArchive, $true)
        $Archive = $cachedArchive
    }

    $output = [IO.Path]::GetFullPath($Destination)
    New-Item -ItemType Directory -Force -Path $output | Out-Null
    & tar -xzf $Archive -C $output -- @libraries
    if ($LASTEXITCODE -ne 0) { throw 'Runtime extraction failed.' }
    "Staged $Platform runtime in $output"
} finally {
    if ($temporaryArchive -and (Test-Path -LiteralPath $temporaryArchive)) {
        Remove-Item -LiteralPath $temporaryArchive
    }
}
