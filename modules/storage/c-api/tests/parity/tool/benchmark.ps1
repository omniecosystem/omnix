# Run from the parity package after dart pub get. Keep build products outside
# the checkout. Only temporary copies of the two Cargo manifests are edited.
param([ValidateRange(1,100)][int]$Pairs=8)
$ErrorActionPreference = 'Stop'
if (!(Test-Path 'tool/benchmark.dart')) { throw 'Run from c-api/tests/parity' }
$out = Join-Path ([IO.Path]::GetTempPath()) ("storage-bench-" + [guid]::NewGuid())
Write-Output "Benchmark artifacts in $out"
$rust = (Resolve-Path '../../../rust').Path.Replace('\','/')
$previous = @{}
$settings = @{
  CARGO_TARGET_DIR=$out
  CARGO_PROFILE_RELEASE_STRIP='symbols'
  CARGO_PROFILE_RELEASE_LTO='thin'
  CARGO_PROFILE_RELEASE_CODEGEN_UNITS='1'
}
try {
  foreach ($key in $settings.Keys) {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key)
    [Environment]::SetEnvironmentVariable($key,$settings[$key])
  }
  New-Item -ItemType Directory "$out/bridge","$out/c" | Out-Null
  Copy-Item '../../../dart-api/rust/src','../../../dart-api/rust/Cargo.toml','../../../dart-api/rust/Cargo.lock' -Destination "$out/bridge" -Recurse
  Add-Content "$out/bridge/Cargo.toml" "`n[patch.crates-io]`nomnix-storage = { path = '$rust' }"
  cargo build --release --manifest-path "$out/bridge/Cargo.toml" --features snapshots
  if ($LASTEXITCODE) {throw 'FRB build failed'}

  # Seed the C build with the same transitive dependency versions.
  Copy-Item '../../src' -Destination "$out/c" -Recurse
  Copy-Item "$out/bridge/Cargo.lock" -Destination "$out/c"
  (Get-Content '../../Cargo.toml' -Raw).Replace('../rust',$rust) |
    Set-Content "$out/c/Cargo.toml" -Encoding utf8
  cargo build --release --manifest-path "$out/c/Cargo.toml"
  if ($LASTEXITCODE) {throw 'C build failed'}
} finally {
  foreach ($key in $previous.Keys) {
    [Environment]::SetEnvironmentVariable($key,$previous[$key])
  }
}

dart compile exe tool/benchmark.dart -o "$out/bench.exe"
if ($LASTEXITCODE) {throw 'Dart compilation failed'}
$libs = @{frb="$out/release/omnix_storage_bridge.dll"; ffi="$out/release/omnix_storage_c.dll"}
$rows=foreach ($pair in 1..$Pairs) {
  $order=if ($pair%2) {'frb','ffi'} else {'ffi','frb'}
  foreach($mode in $order){
    $result = & "$out/bench.exe" $mode $libs[$mode]
    if ($LASTEXITCODE -ne 0) {throw "Failed $mode"}
    $result | ConvertFrom-Json | Add-Member -NotePropertyName pair -NotePropertyValue $pair -PassThru
  }
}
$rows | ConvertTo-Json -Depth 5 | Set-Content "$out/results.json" -Encoding ascii
Write-Output "Saved $($rows.Count) runs to $out/results.json"

function Get-StorageMedian([double[]]$Values) {
  $sorted = @($Values | Sort-Object)
  $middle = [int][math]::Floor($sorted.Count / 2)
  if ($sorted.Count % 2) {return $sorted[$middle]}
  return ($sorted[$middle - 1] + $sorted[$middle]) / 2
}

foreach ($mode in 'frb','ffi') {
  $set = @($rows | Where-Object mode -eq $mode)
  $startup = Get-StorageMedian $set.startupUs
  Write-Output "$mode first query $startup us, DLL $($set[0].dllBytes) bytes"
  foreach ($rss in 'oneRss','eightRss','peakRss') {
    $delta = Get-StorageMedian ($set | ForEach-Object {($_.$rss - $_.initialRss) / 1MB})
    Write-Output "$rss above baseline $([math]::Round($delta,3)) MiB"
  }
  foreach ($workload in 'lookup','page','blob','write1','write25') {
    $samples = $set | ForEach-Object {$_.$workload}
    Write-Output "$workload p50 $(Get-StorageMedian $samples.p50Us) us, p95 $(Get-StorageMedian $samples.p95Us) us, $(Get-StorageMedian $samples.ops) ops/s"
  }
}
