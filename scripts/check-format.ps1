$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $known = Get-Content -LiteralPath "$PSScriptRoot/format-baseline.txt"
    $files = @(cargo fmt --all -- --check --files-with-diff)
    if ($LASTEXITCODE -gt 1 -or ($LASTEXITCODE -ne 0 -and !$files.Count)) {
        throw 'rustfmt failed to inspect the workspace'
    }
    $current = foreach ($path in $files) {
        $full = $path -replace '^\\\\\?\\', ''
        (Resolve-Path -LiteralPath $full -Relative).Substring(2).Replace('\', '/')
    }
    $added = @($current | Where-Object { $_ -and $_ -notin $known })
    if ($added.Count) { throw "Run rustfmt on these files: $($added -join ', ')" }
    $clean = @($known | Where-Object { $_ -notin $current })
    if ($clean.Count) { throw "Remove clean files from scripts/format-baseline.txt: $($clean -join ', ')" }
    Write-Output "Existing files awaiting formatting: $($files.Count)"
    $global:LASTEXITCODE = 0
} finally {
    Pop-Location
}
