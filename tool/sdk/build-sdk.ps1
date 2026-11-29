# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
param(
    [Parameter(Mandatory)][ValidateSet('windows-x64', 'android-arm64')][string]$Platform,
    [Parameter(Mandatory)][ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.]+)?$')][string]$Version,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string]$AndroidSdk = $env:ANDROID_HOME,
    [string]$Gradle = 'gradle',
    [string]$CargoTargetDirectory
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $output) { throw 'Choose a new output directory for the SDK build.' }
if ($Platform -eq 'android-arm64' -and !$AndroidSdk) { throw 'Pass -AndroidSdk or set ANDROID_HOME.' }
New-Item -ItemType Directory -Path $output | Out-Null
$stage = Join-Path $output 'stage'
New-Item -ItemType Directory -Path $stage | Out-Null
$cargoTarget = if ($CargoTargetDirectory) { [IO.Path]::GetFullPath($CargoTargetDirectory) } else { Join-Path $output 'cargo' }
$target = if ($Platform -eq 'windows-x64') { 'x86_64-pc-windows-msvc' } else { 'aarch64-linux-android' }
$features = if ($Platform -eq 'android-arm64') { 'core-litertlm' } else { '' }
$manifestRelative = if ($Platform -eq 'android-arm64') { 'kotlin/native/Cargo.toml' } else { 'modules/omnix_core/c-api/Cargo.toml' }
$manifest = Join-Path $root $manifestRelative

$settings = @{
    OMNIX_CORE_LITERTLM_HOST_PACKAGING = '1'
}
if ($Platform -eq 'android-arm64') {
    $sdk = (Resolve-Path -LiteralPath $AndroidSdk).Path
    $ndkBin = Join-Path $sdk 'ndk/28.2.13676358/toolchains/llvm/prebuilt/windows-x86_64/bin'
    $cc = Join-Path $ndkBin 'aarch64-linux-android31-clang.cmd'
    if (!(Test-Path -LiteralPath $cc -PathType Leaf)) { throw 'Android NDK 28.2.13676358 for Windows is required.' }
    $settings.ANDROID_HOME = $sdk
    $settings.CC_aarch64_linux_android = $cc
    $settings.CXX_aarch64_linux_android = Join-Path $ndkBin 'aarch64-linux-android31-clang++.cmd'
    $settings.AR_aarch64_linux_android = Join-Path $ndkBin 'llvm-ar.exe'
    $settings.RANLIB_aarch64_linux_android = Join-Path $ndkBin 'llvm-ranlib.exe'
    $settings.CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = $cc
    $settings.CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS = '-C link-arg=-Wl,-z,max-page-size=16384'
    $settings.OMNIX_CORE_LITERTLM_ANDROID_LIBRARY = 'libLiteRtLm.so'
}

$saved = @{}
try {
    foreach ($key in $settings.Keys) {
        $saved[$key] = [Environment]::GetEnvironmentVariable($key)
        [Environment]::SetEnvironmentVariable($key, $settings[$key])
    }
    $buildArguments = @('build', '--locked', '--release', '--target', $target, '--target-dir', $cargoTarget, '--manifest-path', $manifest)
    if ($features) { $buildArguments += @('--features', $features) }
    & cargo +1.98.1 @buildArguments
    if ($LASTEXITCODE -ne 0) { throw "Cargo build failed for $Platform." }
    $commit = & git -C $root rev-parse HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Cannot identify the SDK source commit.' }
    $release = Join-Path $cargoTarget "$target/release"
    $documentation = if ($Platform -eq 'windows-x64') { $stage } else { Join-Path $stage 'assets/omnix-sdk' }
    New-Item -ItemType Directory -Force -Path $documentation | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination $documentation
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'LICENSE.rust-mit') -Destination $documentation
    & (Join-Path $PSScriptRoot 'write-notices.ps1') -Manifest $manifest -Target $target `
        -Destination (Join-Path $documentation 'licenses') -Features $features
    @{version = $Version; sourceCommit = $commit; target = $target; externalRuntime = 'LiteRT-LM'} |
        ConvertTo-Json | Set-Content -LiteralPath (Join-Path $documentation 'SDK.json') -Encoding utf8

    if ($Platform -eq 'windows-x64') {
        foreach ($folder in @('include','lib','bin','example','cmake')) {
            New-Item -ItemType Directory -Path (Join-Path $stage $folder) | Out-Null
        }
        $core = Join-Path $root 'modules/omnix_core/c-api'
        Copy-Item -LiteralPath (Join-Path $core 'include/omnix_core.h') -Destination (Join-Path $stage 'include')
        Copy-Item -LiteralPath (Join-Path $release 'omnix_core_c.dll.lib') -Destination (Join-Path $stage 'lib')
        Copy-Item -LiteralPath (Join-Path $release 'omnix_core_c.dll') -Destination (Join-Path $stage 'bin')
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'cmake/OmnixCoreConfig.cmake') -Destination (Join-Path $stage 'cmake')
        foreach ($file in 'CMakeLists.txt','main.cpp') {
            Copy-Item -LiteralPath (Join-Path $root "examples/windows-c/$file") -Destination (Join-Path $stage 'example')
        }
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'stage-runtime.ps1') -Destination $stage
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'WINDOWS.md') -Destination (Join-Path $stage 'README.md')
        $artifact = Join-Path $output "omnix-core-$Version-$Platform.zip"
        & tar -a -cf $artifact -C $stage .
        if ($LASTEXITCODE -ne 0) { throw 'Windows SDK packaging failed.' }
    } else {
        $jni = Join-Path $stage 'jni'
        $arm64 = Join-Path $jni 'arm64-v8a'
        New-Item -ItemType Directory -Path $arm64 | Out-Null
        Copy-Item -LiteralPath (Join-Path $release 'libomnix_kotlin.so') -Destination $arm64
        $project = Join-Path $PSScriptRoot 'android-sdk'
        & $Gradle -p $project assembleRelease "-PomnixJniDirectory=$jni" "-PomnixNoticeAssets=$(Join-Path $stage 'assets')"
        if ($LASTEXITCODE -ne 0) { throw 'Android AAR packaging failed.' }
        $artifact = Join-Path $output "omnix-kotlin-$Version-$Platform.aar"
        Copy-Item -LiteralPath (Join-Path $project 'build/outputs/aar/omnix-android-sdk-release.aar') -Destination $artifact
    }

    $hash = (Get-FileHash -LiteralPath $artifact -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $(Split-Path -Leaf $artifact)" |
        Set-Content -LiteralPath "$artifact.sha256" -Encoding ascii
    $artifact
} finally {
    foreach ($key in $saved.Keys) {
        [Environment]::SetEnvironmentVariable($key, $saved[$key])
    }
}
