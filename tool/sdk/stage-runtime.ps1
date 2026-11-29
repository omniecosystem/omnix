# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
param(
    [Parameter(Mandatory)][ValidateSet('windows-x64', 'android-arm64')][string]$Platform,
    [Parameter(Mandatory)][string]$Destination,
    [string]$Archive
)

$ErrorActionPreference = 'Stop'

if ($Platform -eq 'windows-x64') {
    $digest = 'e505e247b07313c05bbc957b7c33c82f6adb6c6c78eecae03a590319c7d049e2'
    $libraries = @('./LiteRtLm.dll', './libLiteRt.dll', './libGemmaModelConstraintProvider.dll')
    $downloadUrl = 'https://github.com/DenisovAV/flutter_gemma/releases/download/native-v0.17.1-a/litertlm-windows_x86_64.tar.gz'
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
try {
    if ($Archive) {
        $Archive = (Resolve-Path -LiteralPath $Archive).Path
    } else {
        $temporaryArchive = Join-Path ([IO.Path]::GetTempPath()) ("omnix-runtime-" + [guid]::NewGuid() + ".tar.gz")
        Invoke-WebRequest -Uri $downloadUrl -OutFile $temporaryArchive
        $Archive = $temporaryArchive
    }
    if ((Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash -ne $digest) {
        throw "Archive SHA-256 does not match the pinned $Platform runtime."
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
