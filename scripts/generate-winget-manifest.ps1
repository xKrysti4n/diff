[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^\d+\.\d+\.\d+(-[A-Za-z0-9.-]+)?$')]
    [string]$Version,

    [Parameter(Mandatory)]
    [string]$InstallerPath,

    [Parameter(Mandatory)]
    [string]$OutputDir,

    [string]$InstallerUrl = '',
    [string]$InstallerAssetName = 'diff-companion-win-Setup.exe',
    [string]$Repo = 'xKrysti4n/diff',
    [string]$PackageIdentifier = 'xKrysti4n.diff',
    [string]$ManifestVersion = '1.10.0'
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $InstallerPath -PathType Leaf)) {
    throw "Installer not found: $InstallerPath"
}
$installer = Get-Item -LiteralPath $InstallerPath
if ($installer.Length -le 0) { throw "Installer is empty: $InstallerPath" }
$sha256 = (Get-FileHash -LiteralPath $InstallerPath -Algorithm SHA256).Hash.ToUpperInvariant()
if ([string]::IsNullOrWhiteSpace($InstallerUrl)) {
    $InstallerUrl = "https://github.com/$Repo/releases/download/v$Version/$InstallerAssetName"
}
if ($InstallerUrl -notmatch '^https://') { throw "InstallerUrl must use HTTPS: $InstallerUrl" }

$publisherPath = ($PackageIdentifier -split '\.')[0]
$versionDir = Join-Path $OutputDir (Join-Path ($publisherPath.Substring(0, 1).ToLowerInvariant()) (Join-Path $publisherPath (Join-Path ($PackageIdentifier.Split('.')[-1]) $Version)))
New-Item -ItemType Directory -Force -Path $versionDir | Out-Null

function Write-Utf8NoBom {
    param([string]$Path, [string]$Content)
    [IO.File]::WriteAllText($Path, $Content, (New-Object System.Text.UTF8Encoding($false)))
}

$versionYaml = @"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.version.$ManifestVersion.schema.json
PackageIdentifier: $PackageIdentifier
PackageVersion: $Version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: $ManifestVersion
"@
$installerYaml = @"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.installer.$ManifestVersion.schema.json
PackageIdentifier: $PackageIdentifier
PackageVersion: $Version
InstallerLocale: en-US
UpgradeBehavior: install
Installers:
  - Architecture: x64
    InstallerType: exe
    InstallerUrl: $InstallerUrl
    InstallerSha256: $sha256
    InstallerSwitches:
      Silent: --silent
      SilentWithProgress: --silent
    AppsAndFeaturesEntries:
      - DisplayName: diff
        Publisher: diff contributors
ManifestType: installer
ManifestVersion: $ManifestVersion
"@
$localeYaml = @"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.defaultLocale.$ManifestVersion.schema.json
PackageIdentifier: $PackageIdentifier
PackageVersion: $Version
PackageLocale: en-US
Publisher: diff contributors
PublisherUrl: https://github.com/$publisherPath
PublisherSupportUrl: https://github.com/$Repo/issues
PackageName: diff
PackageUrl: https://github.com/$Repo
License: MIT
LicenseUrl: https://github.com/$Repo/blob/main/LICENSE
ShortDescription: Native League of Legends companion with tier lists, builds, live draft analysis, augments and an in-game overlay.
Description: diff is a fast native Windows companion for League of Legends with tier lists, champion builds, live draft analysis, ARAM Mayhem augment recommendations and a Direct3D 11 in-game overlay.
Moniker: diff
Tags:
  - league-of-legends
  - gaming
  - overlay
  - tier-list
  - lcu
ReleaseNotesUrl: https://github.com/$Repo/releases/tag/v$Version
ManifestType: defaultLocale
ManifestVersion: $ManifestVersion
"@

Write-Utf8NoBom (Join-Path $versionDir "$PackageIdentifier.yaml") $versionYaml
Write-Utf8NoBom (Join-Path $versionDir "$PackageIdentifier.installer.yaml") $installerYaml
Write-Utf8NoBom (Join-Path $versionDir "$PackageIdentifier.locale.en-US.yaml") $localeYaml
Write-Output $versionDir
