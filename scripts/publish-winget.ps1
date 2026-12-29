[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^\d+\.\d+\.\d+(-[A-Za-z0-9.-]+)?$')]
    [string]$Version,

    [Parameter(Mandatory)]
    [string]$InstallerUrl,

    [string]$Token = $env:WINGET_GITHUB_TOKEN,
    [ValidateSet('Update', 'Submit')]
    [string]$Mode = 'Update',
    [string]$ManifestDir = '',
    [string]$WingetCreatePath = ''
)

$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($Token)) {
    throw 'WINGET_GITHUB_TOKEN is required to submit a Winget manifest.'
}
if ($InstallerUrl -notmatch '^https://') {
    throw 'InstallerUrl must use HTTPS.'
}

$wingetcreate = $WingetCreatePath
if ([string]::IsNullOrWhiteSpace($wingetcreate)) {
    $command = Get-Command wingetcreate.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $command) {
        $command = Get-Command wingetcreate -ErrorAction SilentlyContinue | Select-Object -First 1
    }
    if ($command) { $wingetcreate = $command.Source }
}
if ([string]::IsNullOrWhiteSpace($wingetcreate) -or -not (Test-Path -LiteralPath $wingetcreate -PathType Leaf)) {
    throw 'wingetcreate was not found. Install it with: winget install --id Microsoft.WingetCreate -e'
}

if ($Mode -eq 'Submit') {
    if ([string]::IsNullOrWhiteSpace($ManifestDir) -or -not (Test-Path -LiteralPath $ManifestDir)) {
        throw 'ManifestDir is required for Mode Submit.'
    }
    & $wingetcreate submit $ManifestDir -t $Token
    if ($LASTEXITCODE -ne 0) { throw "wingetcreate submit failed with exit code $LASTEXITCODE" }
    Write-Output "Submitted Winget manifest for $Version"
    return
}

& $wingetcreate update 'xKrysti4n.diff' -u $InstallerUrl -v $Version -t $Token --submit
if ($LASTEXITCODE -ne 0) { throw "wingetcreate update failed with exit code $LASTEXITCODE" }
Write-Output "Submitted Winget update for $Version"
