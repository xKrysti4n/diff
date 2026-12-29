$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) {
        throw 'Workspace formatting check failed. Run `cargo fmt --all`.'
    }
    Write-Output 'Formatting check passed (0 unformatted files).'
} finally {
    Pop-Location
}
