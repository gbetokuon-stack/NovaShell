# Builds every plugin (workspace + standalone rust-search) and copies them into payload\ per payload.txt.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot

function Build([string]$dir, [string[]]$a) {
    Push-Location $dir
    try {
        cargo build --release @a
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed in $dir" }
    } finally {
        Pop-Location
    }
}

Build $root @('--workspace', '--exclude', 'plugin-launcher')
Build "$root\plugins\rust-search" @()

New-Item -ItemType Directory -Force "$root\payload" | Out-Null
foreach ($l in Get-Content "$root\payload.txt") {
    if ($l -match '^\s*(#|$)') { continue }
    $name, $src = $l -split '=', 2
    Copy-Item (Join-Path $root $src.Trim()) (Join-Path "$root\payload" $name.Trim()) -Force
}
Write-Host "payload\ refreshed" -ForegroundColor Green
