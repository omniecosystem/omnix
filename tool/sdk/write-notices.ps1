# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
param(
    [Parameter(Mandatory)][string]$Manifest,
    [Parameter(Mandatory)][string]$Target,
    [Parameter(Mandatory)][string]$Destination,
    [string]$Features
)

$ErrorActionPreference = 'Stop'
$arguments = @('metadata', '--locked', '--format-version', '1', '--manifest-path', $Manifest, '--filter-platform', $Target)
if ($Features) { $arguments += @('--features', $Features) }
$raw = & cargo +1.98.1 @arguments
if ($LASTEXITCODE -ne 0) { throw 'Could not resolve the SDK dependency notices.' }
$metadata = $raw | ConvertFrom-Json
$packages = @{}
foreach ($package in $metadata.packages) { $packages[$package.id] = $package }
$nodes = @{}
foreach ($node in $metadata.resolve.nodes) { $nodes[$node.id] = $node }

$pending = [Collections.Generic.Queue[string]]::new()
$seen = [Collections.Generic.HashSet[string]]::new()
$pending.Enqueue($metadata.resolve.root)
while ($pending.Count) {
    $id = $pending.Dequeue()
    if (!$seen.Add($id)) { continue }
    foreach ($dependency in $nodes[$id].deps) {
        if ($dependency.dep_kinds | Where-Object { $null -eq $_.kind }) {
            $pending.Enqueue($dependency.pkg)
        }
    }
}

New-Item -ItemType Directory -Force -Path $Destination | Out-Null
$report = foreach ($id in ($seen | Sort-Object)) {
    $package = $packages[$id]
    if (!$package.source) { continue }
    $packageDirectory = Split-Path -Parent $package.manifest_path
    $output = Join-Path $Destination "$($package.name)-$($package.version)"
    $noticeFiles = @(Get-ChildItem -LiteralPath $packageDirectory -Recurse -File |
        Where-Object Name -Match '^(licen[cs]e|notice|copying|copyright|unlicense)([_.-].*|$)|^mit-license')
    if ($package.license_file) {
        $licensePath = [IO.Path]::GetFullPath($package.license_file, $packageDirectory)
        if (!$licensePath.StartsWith($packageDirectory + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
            throw "Declared license for $($package.name) is outside its source package."
        }
        $declared = Get-Item -LiteralPath $licensePath
        if ($noticeFiles.FullName -notcontains $declared.FullName) { $noticeFiles += $declared }
    }
    foreach ($notice in $noticeFiles) {
        $relative = [IO.Path]::GetRelativePath($packageDirectory, $notice.FullName)
        $destinationFile = Join-Path $output $relative
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $destinationFile) | Out-Null
        Copy-Item -LiteralPath $notice.FullName -Destination $destinationFile
    }
    "$($package.name) $($package.version) | $($package.license) | $($package.repository)"
}
@(
    'Native SDK dependency notices'
    'The following Cargo packages are reachable through normal dependencies.'
    'License files from their published source packages are included alongside this list.'
    'The Rust standard library uses the MIT and Apache-2.0 licenses. See LICENSE.rust-mit, LICENSE and https://github.com/rust-lang/rust.'
    'External LiteRT-LM runtimes have separate notices and distribution terms.'
    ''
) + $report | Set-Content -LiteralPath (Join-Path $Destination 'DEPENDENCIES.txt') -Encoding utf8
