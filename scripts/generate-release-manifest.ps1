[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^\d+\.\d+\.\d+(-[A-Za-z0-9.-]+)?$')]
    [string]$Version,

    [Parameter(Mandatory)]
    [string]$SetupPath,

    [Parameter(Mandatory)]
    [string]$PortablePath,

    [Parameter(Mandatory)]
    [string]$OutputPath,

    [string]$Tag = '',
    [string]$Repo = 'xKrysti4n/diff',
    [string]$PublishedAt = ''
)

$ErrorActionPreference = 'Stop'

function Test-DiffSafeAssetName {
    param([string]$Name)
    if ([string]::IsNullOrWhiteSpace($Name)) { return $false }
    if ($Name -notmatch '^[A-Za-z0-9._-]+$') { return $false }
    if ($Name -eq '.' -or $Name -eq '..' -or $Name.Contains('..')) { return $false }
    return $true
}

function Get-DiffFileInfo {
    param([Parameter(Mandatory)][string]$Path)
    $item = Get-Item -LiteralPath $Path -ErrorAction Stop
    if (-not $item.PSIsContainer -and $item.Length -gt 0) {
        return [pscustomobject]@{
            Name = $item.Name
            Size = [int64]$item.Length
            Sha256 = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    }
    throw "Expected a non-empty file: $Path"
}

function New-DiffReleaseManifest {
    param(
        [Parameter(Mandatory)][string]$Version,
        [Parameter(Mandatory)][string]$SetupPath,
        [Parameter(Mandatory)][string]$PortablePath,
        [string]$Tag = '',
        [string]$Repo = 'xKrysti4n/diff',
        [string]$PublishedAt = ''
    )
    if ($Version -notmatch '^\d+\.\d+\.\d+(-[A-Za-z0-9.-]+)?$') {
        throw "Invalid release version '$Version'."
    }
    if ([string]::IsNullOrWhiteSpace($Tag)) { $Tag = "v$Version" }
    if ($Tag -notmatch '^v\d') { throw "Invalid release tag '$Tag'." }
    if (($Tag.TrimStart('v')) -ne $Version) { throw "Release tag '$Tag' does not match version '$Version'." }
    if ([string]::IsNullOrWhiteSpace($PublishedAt)) {
        $PublishedAt = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ', [Globalization.CultureInfo]::InvariantCulture)
    }

    $setup = Get-DiffFileInfo -Path $SetupPath
    $portable = Get-DiffFileInfo -Path $PortablePath
    if (-not (Test-DiffSafeAssetName $setup.Name)) { throw "Unsafe setup asset name '$($setup.Name)'." }
    if (-not (Test-DiffSafeAssetName $portable.Name)) { throw "Unsafe portable asset name '$($portable.Name)'." }

    $baseUrl = "https://github.com/$Repo/releases/download/$Tag/"
    return [ordered]@{
        schemaVersion = 1
        version = $Version
        tag = $Tag
        publishedAt = $PublishedAt
        releaseUrl = "https://github.com/$Repo/releases/tag/$Tag"
        setup = [ordered]@{
            name = $setup.Name
            url = $baseUrl + $setup.Name
            sigUrl = $baseUrl + $setup.Name + '.sig'
            size = $setup.Size
            sha256 = $setup.Sha256
        }
        portable = [ordered]@{
            name = $portable.Name
            url = $baseUrl + $portable.Name
            sigUrl = $baseUrl + $portable.Name + '.sig'
            size = $portable.Size
            sha256 = $portable.Sha256
        }
    }
}

$manifest = New-DiffReleaseManifest -Version $Version -SetupPath $SetupPath -PortablePath $PortablePath -Tag $Tag -Repo $Repo -PublishedAt $PublishedAt
$json = ($manifest | ConvertTo-Json -Depth 6) + "`n"
$outputDir = Split-Path -Parent $OutputPath
if (-not [string]::IsNullOrWhiteSpace($outputDir)) {
    New-Item -ItemType Directory -Force -Path $outputDir | Out-Null
}
[IO.File]::WriteAllText($OutputPath, $json, (New-Object System.Text.UTF8Encoding($false)))
Write-Output "Wrote release manifest $OutputPath ($Version)"
