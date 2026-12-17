# Clippy (warnings are errors) and tests across the workspace and standalone plugins\rust-search.
param([Alias('p')][string]$Package)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot

if (-not $Package -and -not (Test-Path "$root\payload\*.exe")) {
    & "$PSScriptRoot\build-plugins.ps1"
    if ($LASTEXITCODE -ne 0) { exit 1 }
}

$runs = if ($Package) {
    , @($root, @('-p', $Package))
} else {
    @($root, @('--workspace')), @("$root\plugins\rust-search", @())
}

foreach ($r in $runs) {
    Push-Location $r[0]
    $sel = $r[1]
    cargo clippy @sel --all-targets -- -D warnings
    $c = $LASTEXITCODE
    if ($c -eq 0) {
        cargo test @sel
        $c = $LASTEXITCODE
    }
    Pop-Location
    if ($c -ne 0) {
        Write-Host "check: FAILED in $($r[0])" -ForegroundColor Red
        exit 1
    }
}
Write-Host 'check: OK' -ForegroundColor Green
