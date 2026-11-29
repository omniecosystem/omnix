$ErrorActionPreference = 'Stop'
$manifest = Join-Path $PSScriptRoot '../rust/Cargo.toml'

# Inspect normal dependencies, not this repository's test tooling.
$cases = @(
    @{ Features = ''; Modules = @() },
    @{ Features = 'core-litertlm'; Modules = @('omnix-core') },
    @{ Features = 'core-litertlm,agent'; Modules = @('omnix-core', 'omnix-agent') },
    @{ Features = 'native-host,core-litertlm'; Modules = @('omnix-core') },
    @{ Features = 'nexus'; Modules = @('omnix-nexus') },
    @{ Features = 'storage'; Modules = @('omnix-storage') },
    @{ Features = 'core-litertlm,nexus,storage'; Modules = @('omnix-core', 'omnix-nexus', 'omnix-storage') }
)
foreach ($case in $cases) {
    $selection = @('--manifest-path', $manifest, '-p', 'omnix-system', '--no-default-features')
    if ($case.Features) { $selection += @('--features', $case.Features) }
    $tree = & cargo tree @selection --edges normal --prefix none --format '{p}'
    if ($LASTEXITCODE -ne 0) { throw 'Unable to inspect Cargo dependencies' }
    $names = @($tree | ForEach-Object { ($_ -split ' ')[0] })
    if (-not $case.Features -and @($names | Where-Object { $_ -ne 'omnix-system' }).Count) {
        throw 'The foundation unexpectedly pulls in an implementation dependency'
    }
    foreach ($module in @('omnix-core', 'omnix-agent', 'omnix-nexus', 'omnix-storage')) {
        $expected = $case.Modules -contains $module
        if (($names -contains $module) -ne $expected) {
            throw "Unexpected dependency $module for features '$($case.Features)'"
        }
    }
    if ($names -contains 'flutter_rust_bridge' -or $names -contains 'jni') {
        throw "Unexpected language binding dependency for features '$($case.Features)'"
    }
    & cargo check @selection --lib
    if ($LASTEXITCODE -ne 0) { throw "Build failed for features '$($case.Features)'" }
    Write-Host "Verified selection: '$($case.Features)'"
}

$dartManifest = Join-Path $PSScriptRoot '../dart-api/Cargo.toml'
$dartTree = & cargo tree --manifest-path $dartManifest --edges normal --prefix none --format '{p}'
if ($LASTEXITCODE -ne 0) { throw 'Unable to inspect Dart adapter dependencies' }
$dartNames = @($dartTree | ForEach-Object { ($_ -split ' ')[0] })
foreach ($dependency in @('omnix-system', 'flutter_rust_bridge')) {
    if ($dartNames -notcontains $dependency) { throw "Expected Dart adapter dependency $dependency" }
}
& cargo check --manifest-path $dartManifest --lib
if ($LASTEXITCODE -ne 0) { throw 'Dart adapter build failed' }

$kotlinManifest = Join-Path $PSScriptRoot '../kotlin/native/Cargo.toml'
& cargo check --locked --manifest-path $kotlinManifest --lib --features core-litertlm
if ($LASTEXITCODE -ne 0) { throw 'Kotlin adapter build failed' }

$coreCManifest = Join-Path $PSScriptRoot '../modules/omnix_core/c-api/Cargo.toml'
$coreCTree = & cargo tree --locked --manifest-path $coreCManifest --edges normal --prefix none --format '{p}'
if ($LASTEXITCODE -ne 0) { throw 'Unable to inspect Core C API dependencies' }
if ($coreCTree -match '^omnix-agent\s') { throw 'Default Core C API depends on Agent' }
