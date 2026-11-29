# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
param(
    [Parameter(Mandatory)][string]$Aar,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
$aarPath = (Resolve-Path -LiteralPath $Aar).Path
if ((Split-Path -Leaf $aarPath) -notmatch '^omnix-kotlin-([0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.]+)?)-android-arm64\.aar$') {
    throw 'Use a versioned Omnix Android ARM64 SDK AAR.'
}
$version = $Matches[1]
$expectedDigest = ((Get-Content -LiteralPath "$aarPath.sha256").Trim() -split '\s+')[0]
if ((Get-FileHash -LiteralPath $aarPath -Algorithm SHA256).Hash -ne $expectedDigest) {
    throw 'Android SDK AAR checksum mismatch.'
}

$output = [IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Force -Path $output | Out-Null
$archive = Join-Path $output "omnix-android-example-$version.zip"
$sample = Join-Path $PSScriptRoot '../../examples/android-kotlin'
$files = [ordered]@{
    'LICENSE' = Join-Path $PSScriptRoot '../../LICENSE'
    'libs/omnix-kotlin.aar' = $aarPath
}
foreach ($file in 'build.gradle.kts','settings.gradle.kts','runtime.gradle.kts','README.md') {
    $files[$file] = Join-Path $sample $file
}
foreach ($file in 'gradlew','gradlew.bat','gradle/wrapper/gradle-wrapper.jar','gradle/wrapper/gradle-wrapper.properties') {
    $files[$file] = Join-Path $sample $file
}
foreach ($file in Get-ChildItem -LiteralPath (Join-Path $sample 'src') -Recurse -File) {
    $relative = [IO.Path]::GetRelativePath($sample, $file.FullName).Replace('\', '/')
    $files[$relative] = $file.FullName
}
foreach ($file in $files.Values) {
    if (!(Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing sample input: $file" }
}

$stream = [IO.File]::Open($archive, [IO.FileMode]::CreateNew)
try {
    $zip = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Create, $true)
    try {
        foreach ($entry in $files.GetEnumerator()) {
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $entry.Value, $entry.Key) | Out-Null
        }
    } finally { $zip.Dispose() }
} finally { $stream.Dispose() }

$digest = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
"$digest  $(Split-Path -Leaf $archive)" | Set-Content -LiteralPath "$archive.sha256" -Encoding ascii
$archive
