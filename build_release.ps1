# Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.
$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;" + $env:PATH

$cargoToml = Get-Content "Cargo.toml" -Raw
if ($cargoToml -match 'version\s*=\s*"([^"]+)"') {
    $version = $matches[1]
} else {
    $version = "1.0.0"
}

Write-Host "=== Ds4n iOS Keymapper v$version — Release Builder ===" -ForegroundColor Cyan

cargo test
if ($LASTEXITCODE -ne 0) { throw "Cargo tests failed!" }

cargo build --release
if ($LASTEXITCODE -ne 0) { throw "Cargo release build failed!" }

$distDir = Join-Path $PSScriptRoot "dist"
$portableDir = Join-Path $distDir "Ds4n-iOS-Keymapper-v$version"
New-Item -ItemType Directory -Force -Path $portableDir | Out-Null

Copy-Item "target\release\ds4n-ios-keymapper.exe" (Join-Path $portableDir "ds4n-ios-keymapper.exe") -Force
if (Test-Path "dist\ds4n-wda-bridge.exe") {
    Copy-Item "dist\ds4n-wda-bridge.exe" (Join-Path $portableDir "ds4n-wda-bridge.exe") -Force
}
Copy-Item "LICENSE" (Join-Path $portableDir "LICENSE") -Force
Copy-Item "NOTICE.md" (Join-Path $portableDir "NOTICE.md") -Force
Copy-Item "README.md" (Join-Path $portableDir "README.md") -Force

$zipPath = Join-Path $distDir "ds4n-ios-keymapper-v$version-windows-portable.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path "$portableDir\*" -DestinationPath $zipPath

Write-Host ""
Write-Host "Thanh cong! File EXE & ZIP da san sang:" -ForegroundColor Green
Write-Host " - EXE : $portableDir\ds4n-ios-keymapper.exe"
Write-Host " - ZIP : $zipPath"
