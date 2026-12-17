# Full build: every plugin into payload\, then plugin-launcher.exe with all of them embedded.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
& "$PSScriptRoot\build-plugins.ps1"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Push-Location $root
try {
    cargo build --release -p plugin-launcher
    if ($LASTEXITCODE -ne 0) { throw 'plugin-launcher build failed' }
} finally {
    Pop-Location
}

Write-Host "`nDone! Single installer: $root\target\release\plugin-launcher.exe" -ForegroundColor Green
Get-ChildItem "$root\target\release\*.exe" | Select-Object Name, @{N="SizeMB";E={[math]::Round($_.Length/1MB,2)}}
