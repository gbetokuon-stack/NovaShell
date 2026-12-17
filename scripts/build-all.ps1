$ErrorActionPreference = "Stop"

Write-Host "==> Building NovaShell suite modules (release)..." -ForegroundColor Cyan
cargo build --release -p novahub -p novalaunch -p novabar -p novafiles -p novatask -p novaclean
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

New-Item -ItemType Directory -Force -Path "payload" | Out-Null
$bins = @("novahub.exe", "novalaunch.exe", "novabar.exe", "novafiles.exe", "novatask.exe", "novaclean.exe")
foreach ($b in $bins) {
    Copy-Item -Force "target\release\$b" "payload\$b"
}

Write-Host "==> Building standalone single-EXE installer (novasetup.exe)..." -ForegroundColor Cyan
cargo build --release -p novasetup --features bundle-payload
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "`nDone! Output binaries:" -ForegroundColor Green
Get-ChildItem "target\release\*.exe" | Select-Object Name, @{N="SizeMB";E={[math]::Round($_.Length/1MB,2)}}
