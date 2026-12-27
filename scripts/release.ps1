# Tests, builds the portable exe and copies it to the app root.
# Usage (from _source):  powershell -ExecutionPolicy Bypass -File scripts\release.ps1
$ErrorActionPreference = 'Stop'
$src = Split-Path -Parent $PSScriptRoot
$app = Split-Path -Parent $src
Set-Location (Join-Path $src 'native')

$env:RUSTUP_HOME = [Environment]::GetEnvironmentVariable('RUSTUP_HOME', 'User')
$env:CARGO_HOME = [Environment]::GetEnvironmentVariable('CARGO_HOME', 'User')
if ($env:CARGO_HOME) { $env:PATH = "$env:CARGO_HOME\bin;$env:PATH" }

cargo test
if ($LASTEXITCODE) { throw 'tests failed' }
cargo build --release
if ($LASTEXITCODE) { throw 'build failed' }

$exe = 'target\release\mtr-check-list.exe'
Copy-Item $exe (Join-Path $app 'MTR Check list.exe') -Force
Write-Host "OK -> $app\MTR Check list.exe ($([math]::Round((Get-Item $exe).Length / 1MB, 1)) MB)"
