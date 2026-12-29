<#
.SYNOPSIS
    Installs, updates, checks or uninstalls the diff League of Legends companion on Windows x64.

.DESCRIPTION
    Canonical Windows bootstrap installer for diff (mirrored identically in site/install.ps1).
    Downloads the signed release manifest when available (falling back to GitHub Releases for
    legacy releases), verifies the Ed25519 signature and SHA-256 digest of the installer with an
    embedded RFC 8032 verifier against the pinned release signing public key BEFORE stopping any
    companion processes or executing the installer, migrates legacy Inno Setup installs to the
    Velopack installation layout, installs the `diff` command shim, and preserves user settings
    and favorites in %LOCALAPPDATA%\diff.

.PARAMETER Version
    Install or check a specific release version/tag instead of the latest release.

.PARAMETER InstallDir
    Override the installation directory (default: %LOCALAPPDATA%\diff-companion for Velopack,
    or %LOCALAPPDATA%\Programs\diff for legacy releases).

.PARAMETER PublicKey
    Override the pinned Ed25519 release signing public key (for isolated testing).

.PARAMETER NoLaunch
    Do not start diff after a successful install/update.

.PARAMETER Quiet
    Only print errors and the final result. Useful for scripts and CI.

.PARAMETER NoColor
    Disable ANSI colors and status glyphs.

.PARAMETER Uninstall
    Uninstall diff from the current user profile (settings are preserved unless -Purge is set).

.PARAMETER Purge
    With -Uninstall, also remove %LOCALAPPDATA%\diff (settings, cache, fixtures).

.PARAMETER Update
    Update an existing install; exits without reinstalling when already on the latest version.

.PARAMETER Check
    Print the latest release and installed version without installing anything.

.PARAMETER NoPath
    Do not add the diff-app/diff.cmd shim directory to the user PATH.

.EXAMPLE
    irm https://getdiff.pages.dev/install | iex

.EXAMPLE
    irm https://getdiff.pages.dev/install | iex
    # Then use the installed shim (PowerShell reserves the plain `diff` alias):
    diff-app update
    diff-app uninstall
    diff-app version
#>
[CmdletBinding()]
param(
    [string]$Version = $env:DIFF_VERSION,
    [string]$InstallDir = $env:DIFF_INSTALL_DIR,
    [string]$PublicKey = '',
    [switch]$NoLaunch,
    [switch]$Quiet,
    [switch]$NoColor,
    [switch]$Uninstall,
    [switch]$Purge,
    [switch]$Update,
    [switch]$Check,
    [switch]$NoPath
)

$ErrorActionPreference = 'Stop'

if (-not $NoLaunch -and ($env:DIFF_NO_LAUNCH -eq '1' -or $env:DIFF_NO_LAUNCH -eq 'true')) { $NoLaunch = $true }
if (-not $Quiet -and ($env:DIFF_QUIET -eq '1' -or $env:DIFF_QUIET -eq 'true')) { $Quiet = $true }
if (-not $NoColor -and ($env:DIFF_NO_COLOR -eq '1' -or $env:DIFF_NO_COLOR -eq 'true')) { $NoColor = $true }

$Repo = 'xKrysti4n/diff'
$AppName = 'diff'
$PackId = 'diff-companion'
$script:DiffReleaseBase = if (-not [string]::IsNullOrWhiteSpace($env:DIFF_RELEASE_BASE_URL)) {
    $env:DIFF_RELEASE_BASE_URL.Trim().TrimEnd('/')
} else {
    "https://github.com/$Repo/releases"
}
$MaximumArtifactBytes = 268435456
$LegacyUninstallKey = '{8E92D6F4-4B7C-4A21-9D38-3B5A2C8F11D2}_is1'
$DefaultInstallDir = if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    Join-Path $env:LOCALAPPDATA 'Programs\diff'
} else {
    $InstallDir
}
$DefaultVelopackInstallDir = if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    Join-Path $env:LOCALAPPDATA $PackId
} else {
    $InstallDir
}

# Pinned Ed25519 release signing public key (must match DEFAULT_UPDATE_PUBLIC_KEY in updater.rs).
$PinnedPublicKey = "re2V6StkIy0lC7yNziVZkK9xpK0AeOeoRkpbPw0j9sc="
$EffectivePublicKey = if ([string]::IsNullOrWhiteSpace($PublicKey)) {
    $PinnedPublicKey
} else {
    $PublicKey.Trim()
}

$script:DiffQuiet = [bool]$Quiet
$script:DiffNoColor = [bool]$NoColor
$script:DiffAnsi = $false
$script:DiffInteractive = $false
$script:DiffShimDir = Join-Path $env:LOCALAPPDATA 'diff\bin'

$script:AnsiAccent = '38;2;102;229;178'
$script:AnsiText = '38;2;244;244;246'
$script:AnsiSecondary = '38;2;161;161;170'
$script:AnsiMuted = '38;2;113;113;122'
$script:AnsiSuccess = '38;2;74;222;128'
$script:AnsiWarn = '38;2;245;158;11'
$script:AnsiError = '38;2;248;113;113'

function Initialize-DiffConsole {
    $redirected = $false
    try { $redirected = [Console]::IsOutputRedirected } catch { $redirected = $false }
    $supportsVt = $false
    try {
        $prop = $Host.UI.PSObject.Properties['SupportsVirtualTerminal']
        if ($prop -and $prop.Value) { $supportsVt = $true }
    } catch {}
    if ($env:WT_SESSION) { $supportsVt = $true }
    $script:DiffAnsi = (-not $script:DiffNoColor) -and $supportsVt -and (-not $redirected)
    $script:DiffInteractive = (-not $script:DiffQuiet) -and (-not $redirected)
}

function Write-DiffStyled {
    param(
        [string]$Text,
        [string]$Color = 'White',
        [string]$Ansi = '',
        [switch]$NoNewline
    )
    if ($script:DiffAnsi -and $Ansi) {
        $esc = [char]27
        $out = "$esc[${Ansi}m$Text$esc[0m"
        if ($NoNewline) { Write-Host $out -NoNewline } else { Write-Host $out }
    } elseif ($script:DiffNoColor) {
        if ($NoNewline) { Write-Host $Text -NoNewline } else { Write-Host $Text }
    } else {
        if ($NoNewline) { Write-Host $Text -ForegroundColor $Color -NoNewline }
        else { Write-Host $Text -ForegroundColor $Color }
    }
}

function Write-DiffBanner {
    if ($script:DiffQuiet) { return }
    Write-Host ''
    Write-DiffStyled '  diff  //  League of Legends Companion' 'Cyan' $script:AnsiAccent
    Write-DiffStyled '  -----------------------------------------' 'DarkGray' $script:AnsiMuted
    Write-Host ''
}

function Write-DiffStep {
    param([int]$Index, [int]$Total, [string]$Message)
    if ($script:DiffQuiet) { return }
    Write-DiffStyled ("  [{0}/{1}] " -f $Index, $Total) 'DarkGray' $script:AnsiMuted -NoNewline
    Write-DiffStyled $Message 'White' $script:AnsiText
}

function Write-DiffStatus {
    param(
        [string]$Glyph,
        [string]$GlyphColor,
        [string]$GlyphAnsi,
        [string]$Message,
        [string]$MessageColor = 'White',
        [string]$MessageAnsi = ''
    )
    Write-DiffStyled ("  {0} " -f $Glyph) $GlyphColor $GlyphAnsi -NoNewline
    Write-DiffStyled $Message $MessageColor $MessageAnsi
}

function Write-DiffOk {
    param([string]$Message)
    if ($script:DiffQuiet) { return }
    $glyph = if ($script:DiffAnsi) { [string][char]0x2713 } else { 'OK' }
    Write-DiffStatus $glyph 'Green' $script:AnsiSuccess $Message 'White' $script:AnsiText
}

function Write-DiffWarn {
    param([string]$Message)
    if ($script:DiffQuiet) { return }
    $glyph = if ($script:DiffAnsi) { [string][char]0x26A0 } else { '!' }
    Write-DiffStatus $glyph 'Yellow' $script:AnsiWarn $Message 'Yellow' $script:AnsiWarn
}

function Write-DiffFail {
    param([string]$Message)
    $glyph = if ($script:DiffAnsi) { [string][char]0x2717 } else { 'ERR' }
    Write-Host ''
    Write-DiffStatus $glyph 'Red' $script:AnsiError $Message 'Red' $script:AnsiError
    Write-Host ''
}

function Write-DiffDetail {
    param([string]$Message)
    if ($script:DiffQuiet) { return }
    Write-DiffStyled ("        " + $Message) 'DarkGray' $script:AnsiMuted
}

function Write-DiffSuccessBox {
    param([string]$Title, [string[]]$Lines)
    if ($script:DiffQuiet) { return }
    Write-Host ''
    Write-DiffStyled ("  " + $Title) 'Green' $script:AnsiSuccess
    foreach ($line in $Lines) {
        Write-DiffStyled ("  " + $line) 'DarkGray' $script:AnsiMuted
    }
    Write-Host ''
}

function Format-DiffBytes {
    param([double]$Bytes)
    $inv = [Globalization.CultureInfo]::InvariantCulture
    if ($Bytes -ge 1MB) { return ([string]::Format($inv, '{0:0.0} MB', ($Bytes / 1MB))) }
    if ($Bytes -ge 1KB) { return ([string]::Format($inv, '{0:0.0} KB', ($Bytes / 1KB))) }
    return ([string]::Format($inv, '{0:0} B', $Bytes))
}

function Get-DiffProgressBar {
    param([double]$Percent, [int]$Width = 24)
    if ($Width -lt 4) { $Width = 4 }
    $clamped = [Math]::Max(0.0, [Math]::Min(100.0, $Percent))
    $filled = [int][Math]::Round(($clamped / 100.0) * $Width)
    if ($filled -lt 0) { $filled = 0 }
    if ($filled -gt $Width) { $filled = $Width }
    return (('#' * $filled) + ('-' * ($Width - $filled)))
}

function Test-DiffSafeFileName {
    param([string]$Name)
    if ([string]::IsNullOrWhiteSpace($Name)) { return $false }
    if ($Name -notmatch '^[A-Za-z0-9._-]+$') { return $false }
    if ($Name -eq '.' -or $Name -eq '..' -or $Name.Contains('..')) { return $false }
    return $true
}

function Test-DiffPathUnderDir {
    param([string]$Path, [string]$Dir)
    if ([string]::IsNullOrWhiteSpace($Path) -or [string]::IsNullOrWhiteSpace($Dir)) { return $false }
    try {
        $fullPath = [IO.Path]::GetFullPath($Path)
        $fullDir = [IO.Path]::GetFullPath($Dir).TrimEnd('\')
        if ($fullPath -ieq $fullDir) { return $true }
        return $fullPath.StartsWith($fullDir + '\', [StringComparison]::OrdinalIgnoreCase)
    } catch {
        return $false
    }
}

function Get-DiffVersionCoreParts {
    param([string]$Value)
    $text = ([string]$Value).Trim().TrimStart('v')
    if ([string]::IsNullOrWhiteSpace($text)) { return @(0, 0, 0) }
    $core = ($text -split '[-+]', 2)[0]
    $parts = @($core -split '\.')
    $numbers = @()
    foreach ($part in $parts) {
        $n = 0
        if ([int]::TryParse($part, [ref]$n)) { $numbers += $n } else { $numbers += 0 }
    }
    while ($numbers.Count -lt 3) { $numbers += 0 }
    return @($numbers[0], $numbers[1], $numbers[2])
}

function Get-DiffPrerelease {
    param([string]$Value)
    $text = ([string]$Value).Trim().TrimStart('v')
    if ($text.Contains('+')) { $text = ($text -split '\+', 2)[0] }
    if (-not $text.Contains('-')) { return '' }
    return (($text -split '-', 2)[1])
}

function Compare-DiffVersions {
    param([string]$Left, [string]$Right)
    $l = Get-DiffVersionCoreParts $Left
    $r = Get-DiffVersionCoreParts $Right
    for ($i = 0; $i -lt 3; $i++) {
        if ($l[$i] -lt $r[$i]) { return -1 }
        if ($l[$i] -gt $r[$i]) { return 1 }
    }
    $lp = Get-DiffPrerelease $Left
    $rp = Get-DiffPrerelease $Right
    if ($lp -eq $rp) { return 0 }
    if ($lp -eq '') { return 1 }
    if ($rp -eq '') { return -1 }
    $cmp = [StringComparer]::OrdinalIgnoreCase.Compare($lp, $rp)
    if ($cmp -lt 0) { return -1 }
    if ($cmp -gt 0) { return 1 }
    return 0
}

function ConvertFrom-DiffReleaseManifest {
    param([Parameter(Mandatory)]$Manifest)
    $version = [string]$Manifest.version
    $tag = [string]$Manifest.tag
    if ([string]::IsNullOrWhiteSpace($version) -or $version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+([-.+][A-Za-z0-9.-]+)?$') {
        throw 'Release manifest has an invalid version.'
    }
    if ([string]::IsNullOrWhiteSpace($tag)) { $tag = "v$version" }
    $tag = $tag.Trim()
    if ($tag -notmatch '^v[0-9A-Za-z._-]+$') { throw 'Release manifest has an invalid tag.' }
    if (($tag.TrimStart('v')) -ne $version) { throw 'Release manifest tag does not match its version.' }

    $setupName = 'diff-companion-win-Setup.exe'
    if ($Manifest.setup -and -not [string]::IsNullOrWhiteSpace([string]$Manifest.setup.name)) {
        $setupName = [string]$Manifest.setup.name
    }
    $portableName = 'diff-companion-win-Portable.zip'
    if ($Manifest.portable -and -not [string]::IsNullOrWhiteSpace([string]$Manifest.portable.name)) {
        $portableName = [string]$Manifest.portable.name
    }
    if (-not (Test-DiffSafeFileName $setupName) -or -not (Test-DiffSafeFileName $portableName)) {
        throw 'Release manifest contains unsafe asset names.'
    }

    $baseUrl = "$($script:DiffReleaseBase)/download/$tag/"
    $setupSize = 0L
    $portableSize = 0L
    $setupSha = ''
    if ($Manifest.setup -and $Manifest.setup.size) { $setupSize = [int64]$Manifest.setup.size }
    if ($Manifest.portable -and $Manifest.portable.size) { $portableSize = [int64]$Manifest.portable.size }
    if ($Manifest.setup -and $Manifest.setup.sha256) { $setupSha = [string]$Manifest.setup.sha256 }

    return [pscustomobject]@{
        Mode = 'velopack'
        Version = $version
        Tag = $tag
        ReleaseUrl = "$($script:DiffReleaseBase)/tag/$tag"
        PublishedAt = [string]$Manifest.publishedAt
        SetupName = $setupName
        SetupUrl = $baseUrl + $setupName
        SetupSigUrl = $baseUrl + $setupName + '.sig'
        SetupSize = $setupSize
        SetupSha256 = $setupSha
        PortableName = $portableName
        PortableUrl = $baseUrl + $portableName
        PortableSigUrl = $baseUrl + $portableName + '.sig'
        PortableSize = $portableSize
        Notes = ''
    }
}

function Get-DiffReleaseInfo {
    param([string]$RequestedVersion)
    $tag = $null
    if (-not [string]::IsNullOrWhiteSpace($RequestedVersion)) {
        $clean = $RequestedVersion.Trim()
        $tag = if ($clean.StartsWith('v')) { $clean } else { "v$clean" }
        $manifestUrl = "$($script:DiffReleaseBase)/download/$tag/latest.json"
    } else {
        $manifestUrl = "$($script:DiffReleaseBase)/latest/download/latest.json"
    }

    $manifestRaw = $null
    try {
        $response = Invoke-WebRequest -Uri $manifestUrl -UseBasicParsing -Headers @{ 'User-Agent' = 'diff-installer' } -TimeoutSec 20
        if ($response.StatusCode -eq 200 -and $response.Content) {
            if ($response.Content -is [byte[]]) {
                $manifestRaw = [Text.Encoding]::UTF8.GetString($response.Content)
            } else {
                $manifestRaw = [string]$response.Content
            }
        }
    } catch {
        $manifestRaw = $null
    }
    if ($manifestRaw) {
        try {
            $parsed = $manifestRaw | ConvertFrom-Json
            return ConvertFrom-DiffReleaseManifest -Manifest $parsed
        } catch {
            Write-DiffWarn "Release manifest was invalid; falling back to GitHub API ($($_.Exception.Message))."
        }
    }

    if (-not [string]::IsNullOrWhiteSpace($env:DIFF_RELEASE_BASE_URL)) {
        throw "Release manifest not found or invalid at $manifestUrl."
    }

    $apiUrl = if ($tag) {
        "https://api.github.com/repos/$Repo/releases/tags/$tag"
    } else {
        "https://api.github.com/repos/$Repo/releases/latest"
    }
    try {
        $release = Invoke-RestMethod -Uri $apiUrl -UseBasicParsing -Headers @{
            'User-Agent' = 'diff-installer'
            'Accept' = 'application/vnd.github+json'
        } -TimeoutSec 25
    } catch {
        $statusCode = $null
        try { if ($_.Exception.Response -and $_.Exception.Response.StatusCode) { $statusCode = [int]$_.Exception.Response.StatusCode } } catch {}
        if ($statusCode -eq 404) {
            if ($tag) { throw "No published release found for $tag." }
            throw "No published release found at https://github.com/$Repo/releases yet."
        }
        if ($statusCode -eq 403) {
            throw 'GitHub API rate limit reached. Try again in a few minutes or download from https://github.com/xKrysti4n/diff/releases.'
        }
        throw "Failed to query GitHub Releases: $($_.Exception.Message)"
    }

    $resolvedTag = [string]$release.tag_name
    if ([string]::IsNullOrWhiteSpace($resolvedTag)) { throw 'Release metadata is missing tag_name.' }
    $resolvedVersion = $resolvedTag.TrimStart('v')
    $assets = @($release.assets)
    $assetByName = @{}
    foreach ($asset in $assets) {
        $name = [string]$asset.name
        if (-not [string]::IsNullOrWhiteSpace($name)) { $assetByName[$name] = $asset }
    }

    $velopackSetupAsset = $null
    $velopackPortableAsset = $null
    $legacySetupAsset = $null
    $legacyPortableAsset = $null
    foreach ($asset in $assets) {
        $name = [string]$asset.name
        if ($name -match '(?i)^diff-companion-.*Setup\.exe$') {
            if (-not $velopackSetupAsset) { $velopackSetupAsset = $asset }
        } elseif ($name -match '(?i)-setup\.exe$' -and $name -notmatch '(?i)debug') {
            if (-not $legacySetupAsset) { $legacySetupAsset = $asset }
        }
        if ($name -match '(?i)^diff-companion-.*Portable\.zip$') {
            if (-not $velopackPortableAsset) { $velopackPortableAsset = $asset }
        } elseif ($name -match '(?i)\.zip$' -and $name -match '(?i)windows') {
            if (-not $legacyPortableAsset) { $legacyPortableAsset = $asset }
        }
    }

    $isVelopack = $assetByName.ContainsKey('releases.win.json') -or ($null -ne $velopackSetupAsset)
    if ($isVelopack) {
        $setupAsset = $velopackSetupAsset
        $portableAsset = $velopackPortableAsset
    } else {
        $setupAsset = $legacySetupAsset
        $portableAsset = $legacyPortableAsset
    }

    if ($isVelopack) {
        $setupName = if ($setupAsset) { [string]$setupAsset.name } else { 'diff-companion-win-Setup.exe' }
        $portableName = if ($portableAsset) { [string]$portableAsset.name } else { 'diff-companion-win-Portable.zip' }
        if (-not (Test-DiffSafeFileName $setupName) -or -not (Test-DiffSafeFileName $portableName)) {
            throw "Release $resolvedTag contains unsafe asset names."
        }
        $sigName = $setupName + '.sig'
        if (-not $assetByName.ContainsKey($sigName)) {
            throw "Release $resolvedTag is missing required signature metadata ($sigName). Refusing unverified install."
        }
        $baseUrl = "$($script:DiffReleaseBase)/download/$resolvedTag/"
        $setupSize = if ($setupAsset) { [int64]$setupAsset.size } else { 0L }
        $portableSize = if ($portableAsset) { [int64]$portableAsset.size } else { 0L }
        return [pscustomobject]@{
            Mode = 'velopack'
            Version = $resolvedVersion
            Tag = $resolvedTag
            ReleaseUrl = [string]$release.html_url
            PublishedAt = [string]$release.published_at
            SetupName = $setupName
            SetupUrl = $baseUrl + $setupName
            SetupSigUrl = $baseUrl + $sigName
            SetupSize = $setupSize
            SetupSha256 = ''
            PortableName = $portableName
            PortableUrl = $baseUrl + $portableName
            PortableSigUrl = $baseUrl + $portableName + '.sig'
            PortableSize = $portableSize
            Notes = [string]$release.body
        }
    }

    if (-not $setupAsset) {
        throw "Release $resolvedTag does not contain a Windows installer (*-setup.exe)."
    }
    $legacySetupName = [string]$setupAsset.name
    $sigAssetName = $legacySetupName + '.sig'
    if (-not $assetByName.ContainsKey($sigAssetName)) {
        throw "Release $resolvedTag is missing required signature metadata ($sigAssetName). Refusing unverified install."
    }
    $portableName = if ($portableAsset) { [string]$portableAsset.name } else { "diff-$resolvedVersion-windows-x86_64-portable.zip" }
    $baseUrl = "$($script:DiffReleaseBase)/download/$resolvedTag/"
    return [pscustomobject]@{
        Mode = 'legacy'
        Version = $resolvedVersion
        Tag = $resolvedTag
        ReleaseUrl = [string]$release.html_url
        PublishedAt = [string]$release.published_at
        SetupName = $legacySetupName
        SetupUrl = $baseUrl + $legacySetupName
        SetupSigUrl = $baseUrl + $sigAssetName
        SetupSize = [int64]$setupAsset.size
        SetupSha256 = ''
        PortableName = $portableName
        PortableUrl = $baseUrl + $portableName
        PortableSigUrl = $baseUrl + $portableName + '.sig'
        PortableSize = if ($portableAsset) { [int64]$portableAsset.size } else { 0L }
        Notes = [string]$release.body
    }
}

function Get-DiffRegistryInstallProperties {
    param([string]$KeyPath)
    if (-not (Test-Path -LiteralPath $KeyPath)) { return $null }
    try { return (Get-ItemProperty -LiteralPath $KeyPath -ErrorAction Stop) } catch { return $null }
}

function Get-DiffInstallRecord {
    param([ValidateSet('velopack', 'legacy')][string]$Mode)
    if ($Mode -eq 'velopack') {
        $keyPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$PackId"
        $props = Get-DiffRegistryInstallProperties $keyPath
        $root = if ($props -and $props.InstallLocation) { [string]$props.InstallLocation } else { Join-Path $env:LOCALAPPDATA $PackId }
        $sqVersion = Join-Path $root 'current\sq.version'
        if (-not $props -and -not (Test-Path -LiteralPath $sqVersion)) { return $null }
        $installedVersion = ''
        if ($props -and $props.DisplayVersion) { $installedVersion = [string]$props.DisplayVersion }
        if ([string]::IsNullOrWhiteSpace($installedVersion) -and (Test-Path -LiteralPath $sqVersion)) {
            try {
                $xml = [xml](Get-Content -LiteralPath $sqVersion -Raw)
                $installedVersion = [string]$xml.package.metadata.version
            } catch {}
        }
        $stub = Join-Path $root 'diff.exe'
        if (-not (Test-Path -LiteralPath $stub)) { $stub = Join-Path $root 'diff-desktop.exe' }
        return [pscustomobject]@{
            Mode = 'velopack'
            InstallDir = $root
            Version = $installedVersion
            StubExe = $stub
            Uninstaller = (Join-Path $root 'Update.exe')
            UninstallString = if ($props) { [string]$props.UninstallString } else { '' }
            QuietUninstallString = if ($props) { [string]$props.QuietUninstallString } else { '' }
        }
    }

    if ($env:DIFF_IGNORE_LEGACY_INSTALL -eq '1' -or $env:DIFF_IGNORE_LEGACY_INSTALL -eq 'true') {
        return $null
    }
    $keys = @(
        "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$LegacyUninstallKey",
        "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$LegacyUninstallKey",
        "HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\$LegacyUninstallKey"
    )
    $props = $null
    foreach ($key in $keys) {
        $found = Get-DiffRegistryInstallProperties $key
        if ($found) { $props = $found; break }
    }
    $root = if ($props -and $props.InstallLocation) { [string]$props.InstallLocation } else { Join-Path $env:LOCALAPPDATA 'Programs\diff' }
    $uninstaller = Join-Path $root 'unins000.exe'
    $desktopExe = Join-Path $root 'diff-desktop.exe'
    if (-not $props -and -not (Test-Path -LiteralPath $uninstaller) -and -not (Test-Path -LiteralPath $desktopExe)) { return $null }
    $installedVersion = if ($props -and $props.DisplayVersion) { [string]$props.DisplayVersion } else { '' }
    return [pscustomobject]@{
        Mode = 'legacy'
        InstallDir = $root
        Version = $installedVersion
        StubExe = $desktopExe
        Uninstaller = $uninstaller
        UninstallString = if ($props) { [string]$props.UninstallString } else { '' }
        QuietUninstallString = if ($props) { [string]$props.QuietUninstallString } else { '' }
    }
}

function Get-DiffInstalledInfo {
    $velopack = Get-DiffInstallRecord 'velopack'
    if ($velopack) { return $velopack }
    return (Get-DiffInstallRecord 'legacy')
}

function Stop-DiffProcessesInDir {
    param([string]$Dir)
    if ([string]::IsNullOrWhiteSpace($Dir)) { return }
    Get-Process -Name 'diff-desktop', 'diff-service', 'diff-overlay' -ErrorAction SilentlyContinue |
        ForEach-Object {
            $processPath = $null
            try { $processPath = $_.Path } catch {}
            if ($processPath -and (Test-DiffPathUnderDir $processPath $Dir)) {
                try { Stop-Process -Id $_.Id -Force -ErrorAction Stop } catch {}
            }
        }
    Start-Sleep -Milliseconds 350
}

function Wait-DiffProcessWithSpinner {
    param([System.Diagnostics.Process]$Process, [string]$Message = 'Working...')
    if (-not $script:DiffInteractive) {
        $Process.WaitForExit()
        return $Process.ExitCode
    }
    $frames = @('|', '/', '-', '\')
    $index = 0
    $esc = [char]27
    while (-not $Process.HasExited) {
        $line = ("  {0} {1}" -f $frames[$index % 4], $Message).PadRight(78)
        if ($script:DiffAnsi) { Write-Host ("`r" + $line + $esc + '[K') -NoNewline }
        else { Write-Host ("`r" + $line) -NoNewline }
        $index++
        Start-Sleep -Milliseconds 90
    }
    Write-Host ("`r" + (' ' * 78) + "`r") -NoNewline
    $Process.Refresh()
    return $Process.ExitCode
}

function Invoke-DiffDownload {
    param(
        [Parameter(Mandatory)][string]$Uri,
        [Parameter(Mandatory)][string]$OutFile,
        [string]$Label = 'Downloading',
        [switch]$NoProgress,
        [int64]$ExpectedSize = 0
    )
    $parent = Split-Path -Parent $OutFile
    if ($parent) { New-Item -ItemType Directory -Force -Path $parent | Out-Null }
    $useProgress = $script:DiffInteractive -and (-not $NoProgress) -and (-not $script:DiffQuiet)
    if (-not $useProgress) {
        Invoke-WebRequest -Uri $Uri -OutFile $OutFile -UseBasicParsing -Headers @{ 'User-Agent' = 'diff-installer' } -TimeoutSec 300
        return
    }

    Add-Type -AssemblyName System.Net.Http | Out-Null
    $handler = New-Object System.Net.Http.HttpClientHandler
    $client = New-Object System.Net.Http.HttpClient($handler)
    $client.Timeout = [TimeSpan]::FromMinutes(10)
    $client.DefaultRequestHeaders.UserAgent.ParseAdd('diff-installer/1.0')
    $response = $null
    $stream = $null
    $out = $null
    $esc = [char]27
    try {
        $response = $client.GetAsync($Uri, [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
        if (-not $response.IsSuccessStatusCode) {
            throw "HTTP $([int]$response.StatusCode) $($response.ReasonPhrase)"
        }
        $total = 0L
        if ($response.Content.Headers.ContentLength.HasValue) {
            $total = [int64]$response.Content.Headers.ContentLength.Value
        } elseif ($ExpectedSize -gt 0) {
            $total = $ExpectedSize
        }
        $stream = $response.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
        $out = [System.IO.File]::Create($OutFile)
        $buffer = New-Object byte[] 65536
        $downloaded = 0L
        $stopwatch = [System.Diagnostics.Stopwatch]::StartNew()
        $lastDraw = [DateTime]::MinValue
        $drawn = $false
        while (($read = $stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
            $out.Write($buffer, 0, $read)
            $downloaded += $read
            $now = [DateTime]::UtcNow
            if ((($now - $lastDraw).TotalMilliseconds -ge 100) -or ($total -gt 0 -and $downloaded -ge $total)) {
                $lastDraw = $now
                $drawn = $true
                $percent = if ($total -gt 0) { [Math]::Min(100.0, ($downloaded / $total) * 100.0) } else { 0.0 }
                $elapsed = $stopwatch.Elapsed.TotalSeconds
                $speed = if ($elapsed -gt 0.001) { $downloaded / $elapsed } else { 0.0 }
                $etaText = '--:--'
                if ($speed -gt 1 -and $total -gt $downloaded) {
                    $eta = [TimeSpan]::FromSeconds(($total - $downloaded) / $speed)
                    $etaText = ("{0:00}:{1:00}" -f [int][Math]::Floor($eta.TotalMinutes), $eta.Seconds)
                }
                $bar = Get-DiffProgressBar $percent 24
                if ($total -gt 0) {
                    $line = "  {0}  [{1}] {2,3:0}%  {3}/{4}  {5}/s  ETA {6}" -f $Label, $bar, $percent, (Format-DiffBytes $downloaded), (Format-DiffBytes $total), (Format-DiffBytes $speed), $etaText
                } else {
                    $line = "  {0}  [{1}]  {2}  {3}/s" -f $Label, $bar, (Format-DiffBytes $downloaded), (Format-DiffBytes $speed)
                }
                $width = 110
                try { $width = [Math]::Max(40, [Console]::WindowWidth - 1) } catch {}
                if ($line.Length -gt $width) { $line = $line.Substring(0, $width) } else { $line = $line.PadRight($width) }
                if ($script:DiffAnsi) { Write-Host ("`r" + $line + $esc + '[K') -NoNewline }
                else { Write-Host ("`r" + $line) -NoNewline }
            }
        }
        if ($drawn) { Write-Host '' }
    } finally {
        if ($out) { $out.Dispose() }
        if ($stream) { $stream.Dispose() }
        if ($response) { $response.Dispose() }
        if ($client) { $client.Dispose() }
        if ($handler) { $handler.Dispose() }
    }
}

function Initialize-DiffEd25519Verifier {
    if ('DiffReleaseVerifier.Ed25519' -as [type]) {
        return
    }
    $source = @'
using System;
using System.Numerics;
using System.Security.Cryptography;
using System.Text;

namespace DiffReleaseVerifier
{
    public static class Ed25519
    {
        private static readonly BigInteger P = (BigInteger.One << 255) - 19;
        private static readonly BigInteger L = (BigInteger.One << 252) + BigInteger.Parse("27742317777372353535851937790883648493");
        private static readonly BigInteger D = Mod(new BigInteger(-121665) * ModInv(new BigInteger(121666), P));
        private static readonly BigInteger TwoD = Mod(D * 2);
        private static readonly BigInteger I = BigInteger.ModPow(new BigInteger(2), (P - 1) / 4, P);
        private static readonly Point BasePoint = MakeBasePoint();

        private struct Point
        {
            public BigInteger X, Y, Z, T;
            public Point(BigInteger x, BigInteger y, BigInteger z, BigInteger t)
            {
                X = x; Y = y; Z = z; T = t;
            }
        }

        private static BigInteger Mod(BigInteger a)
        {
            BigInteger r = a % P;
            return r.Sign < 0 ? r + P : r;
        }

        private static BigInteger ModInv(BigInteger a, BigInteger m)
        {
            return BigInteger.ModPow(Mod(a), m - 2, m);
        }

        private static BigInteger FromLittleEndianUnsigned(byte[] bytes, int offset, int length)
        {
            byte[] copy = new byte[length + 1];
            Buffer.BlockCopy(bytes, offset, copy, 0, length);
            copy[length] = 0; // force positive sign
            return new BigInteger(copy);
        }

        private static Point MakeBasePoint()
        {
            BigInteger y = Mod(new BigInteger(4) * ModInv(new BigInteger(5), P));
            BigInteger x = RecoverX(y, 0);
            return new Point(x, y, BigInteger.One, Mod(x * y));
        }

        private static BigInteger RecoverX(BigInteger y, int sign)
        {
            if (y >= P) throw new ArgumentException("Point y coordinate out of range");
            BigInteger y2 = Mod(y * y);
            BigInteger u = Mod(y2 - 1);
            BigInteger v = Mod(D * y2 + 1);
            BigInteger v3 = Mod(Mod(v * v) * v);
            BigInteger v7 = Mod(Mod(v3 * v3) * v);
            BigInteger x = Mod(u * v3 * BigInteger.ModPow(Mod(u * v7), (P - 5) / 8, P));
            BigInteger vx2 = Mod(v * Mod(x * x));
            if (vx2 != u)
            {
                if (vx2 == Mod(-u))
                {
                    x = Mod(x * I);
                }
                else
                {
                    throw new ArgumentException("Point is not on Ed25519 curve");
                }
            }
            if (x.IsZero && sign == 1)
            {
                throw new ArgumentException("Invalid zero-x negative sign");
            }
            if (((int)(x & 1)) != sign)
            {
                x = P - x;
            }
            return x;
        }

        private static Point DecodePoint(byte[] enc)
        {
            if (enc == null || enc.Length != 32)
            {
                throw new ArgumentException("Encoded point must be 32 bytes");
            }
            byte[] copy = (byte[])enc.Clone();
            int sign = (copy[31] >> 7) & 1;
            copy[31] &= 0x7F;
            BigInteger y = FromLittleEndianUnsigned(copy, 0, 32);
            BigInteger x = RecoverX(y, sign);
            return new Point(x, y, BigInteger.One, Mod(x * y));
        }

        private static Point PointAdd(Point a, Point b)
        {
            BigInteger A = Mod((a.Y - a.X) * (b.Y - b.X));
            BigInteger B = Mod((a.Y + a.X) * (b.Y + b.X));
            BigInteger C = Mod(Mod(a.T * TwoD) * b.T);
            BigInteger Dd = Mod(Mod(a.Z * 2) * b.Z);
            BigInteger E = Mod(B - A);
            BigInteger F = Mod(Dd - C);
            BigInteger G = Mod(Dd + C);
            BigInteger H = Mod(B + A);
            return new Point(Mod(E * F), Mod(G * H), Mod(F * G), Mod(E * H));
        }

        private static Point ScalarMult(Point p, BigInteger s)
        {
            Point q = new Point(BigInteger.Zero, BigInteger.One, BigInteger.One, BigInteger.Zero);
            Point addend = p;
            BigInteger k = s;
            while (k.Sign > 0)
            {
                if (!((k & 1).IsZero))
                {
                    q = PointAdd(q, addend);
                }
                addend = PointAdd(addend, addend);
                k >>= 1;
            }
            return q;
        }

        private static bool PointsEqual(Point a, Point b)
        {
            return Mod(a.X * b.Z) == Mod(b.X * a.Z) && Mod(a.Y * b.Z) == Mod(b.Y * a.Z);
        }

        public static byte[] ParsePublicKey(string rawKey)
        {
            if (string.IsNullOrWhiteSpace(rawKey))
            {
                throw new ArgumentException("Trusted public key is empty.");
            }
            string trimmed = rawKey.Trim();
            byte[] decoded = Convert.FromBase64String(trimmed);
            byte[] key = new byte[32];
            if (decoded.Length == 32)
            {
                Buffer.BlockCopy(decoded, 0, key, 0, 32);
            }
            else if (decoded.Length == 42 && decoded[0] == (byte)'E' && decoded[1] == (byte)'d')
            {
                Buffer.BlockCopy(decoded, 10, key, 0, 32);
            }
            else
            {
                throw new ArgumentException("Unsupported Ed25519 public key length.");
            }
            bool allZero = true;
            for (int i = 0; i < 32; i++)
            {
                if (key[i] != 0) { allZero = false; break; }
            }
            if (allZero) throw new ArgumentException("Ed25519 public key cannot be all zeros.");
            return key;
        }

        public static bool VerifySignature(string rawPublicKey, string payloadUtf8, string signatureBase64)
        {
            try
            {
                byte[] pub = ParsePublicKey(rawPublicKey);
                byte[] sig = Convert.FromBase64String(signatureBase64.Trim());
                if (sig.Length != 64) return false;

                byte[] rBytes = new byte[32];
                Buffer.BlockCopy(sig, 0, rBytes, 0, 32);
                BigInteger s = FromLittleEndianUnsigned(sig, 32, 32);
                if (s >= L) return false;

                Point A = DecodePoint(pub);
                Point R = DecodePoint(rBytes);

                byte[] msg = Encoding.UTF8.GetBytes(payloadUtf8);
                byte[] hashInput = new byte[64 + msg.Length];
                Buffer.BlockCopy(rBytes, 0, hashInput, 0, 32);
                Buffer.BlockCopy(pub, 0, hashInput, 32, 32);
                Buffer.BlockCopy(msg, 0, hashInput, 64, msg.Length);

                byte[] h;
                using (SHA512 sha = SHA512.Create())
                {
                    h = sha.ComputeHash(hashInput);
                }
                BigInteger k = FromLittleEndianUnsigned(h, 0, 64) % L;

                Point lhs = ScalarMult(BasePoint, s);
                Point rhs = PointAdd(R, ScalarMult(A, k));
                return PointsEqual(lhs, rhs);
            }
            catch
            {
                return false;
            }
        }
    }
}
'@
    if ($PSVersionTable.PSEdition -eq 'Core') {
        Add-Type -TypeDefinition $source
    } else {
        Add-Type -TypeDefinition $source -ReferencedAssemblies 'System.Numerics'
    }
}

function Read-DiffSignatureEnvelope {
    param(
        [Parameter(Mandatory)][string]$SigPath,
        [Parameter(Mandatory)][string]$ExpectedFileName,
        [Parameter(Mandatory)][string]$TrustedPublicKey
    )
    if (-not (Test-Path -LiteralPath $SigPath -PathType Leaf)) {
        throw "Signature file is missing: $SigPath"
    }
    if (-not (Test-DiffSafeFileName $ExpectedFileName)) {
        throw "Unsafe release artifact filename '$ExpectedFileName'."
    }
    $sigObject = Get-Content -LiteralPath $SigPath -Raw | ConvertFrom-Json
    if ($sigObject.version -ne 1 -or $sigObject.algorithm -cne 'ed25519-sha256') {
        throw 'Unsupported signature format or algorithm.'
    }
    if ($sigObject.file -cne $ExpectedFileName) {
        throw "Signature file target '$($sigObject.file)' does not match '$ExpectedFileName'."
    }
    if ([string]::IsNullOrWhiteSpace([string]$sigObject.signature)) {
        throw 'Signature field is empty.'
    }
    $declaredSize = [int64]$sigObject.size
    if ($declaredSize -le 0 -or $declaredSize -gt $MaximumArtifactBytes) {
        throw "Signature declares an invalid artifact size ($declaredSize bytes)."
    }
    $declaredHash = ([string]$sigObject.sha256).Trim().ToLowerInvariant()
    if ($declaredHash -notmatch '^[0-9a-f]{64}$') {
        throw 'Signature contains an invalid SHA-256 hex digest.'
    }
    Initialize-DiffEd25519Verifier
    $canonicalPayload = "diff-release-v1`n$ExpectedFileName`n$declaredSize`n$declaredHash`n"
    $validSignature = [DiffReleaseVerifier.Ed25519]::VerifySignature(
        $TrustedPublicKey,
        $canonicalPayload,
        [string]$sigObject.signature
    )
    if (-not $validSignature) {
        throw 'Ed25519 cryptographic signature verification failed against the trusted diff release key. Refusing to execute installer.'
    }
    return [pscustomobject]@{
        File = $ExpectedFileName
        Size = $declaredSize
        Sha256 = $declaredHash
        Signature = [string]$sigObject.signature
    }
}

function Verify-DiffSignedArtifact {
    param(
        [Parameter(Mandatory)][string]$ArtifactPath,
        [Parameter(Mandatory)][string]$SigPath,
        [Parameter(Mandatory)][string]$ExpectedFileName,
        [Parameter(Mandatory)][string]$TrustedPublicKey
    )
    if (-not (Test-Path -LiteralPath $ArtifactPath -PathType Leaf) -or -not (Test-Path -LiteralPath $SigPath -PathType Leaf)) {
        throw 'Downloaded installer or signature file is missing.'
    }
    $envelope = Read-DiffSignatureEnvelope -SigPath $SigPath -ExpectedFileName $ExpectedFileName -TrustedPublicKey $TrustedPublicKey
    $fileInfo = Get-Item -LiteralPath $ArtifactPath
    if ($fileInfo.Length -le 0 -or $fileInfo.Length -ne $envelope.Size) {
        throw "Installer size mismatch (got $($fileInfo.Length) bytes, expected $($envelope.Size) bytes)."
    }
    $actualHash = (Get-FileHash -LiteralPath $ArtifactPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actualHash -cne $envelope.Sha256) {
        throw 'Installer SHA-256 digest mismatch. Existing installation was not modified.'
    }
    return $envelope
}

function Remove-DiffLegacyInstall {
    param($Record)
    if (-not $Record) { return }
    $installDir = [string]$Record.InstallDir
    if ([string]::IsNullOrWhiteSpace($installDir)) { return }
    Stop-DiffProcessesInDir $installDir
    $uninstaller = [string]$Record.Uninstaller
    if (-not [string]::IsNullOrWhiteSpace($uninstaller) -and (Test-Path -LiteralPath $uninstaller -PathType Leaf)) {
        try {
            $proc = Start-Process -FilePath $uninstaller -ArgumentList @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART') -PassThru -ErrorAction Stop
            [void](Wait-DiffProcessWithSpinner -Process $proc -Message 'Removing legacy installation...')
        } catch {
            Write-DiffWarn "Legacy uninstaller failed: $($_.Exception.Message)"
        }
    }
    Start-Sleep -Milliseconds 500
    if ((Test-Path -LiteralPath $installDir) -and (Test-DiffPathUnderDir $installDir $env:LOCALAPPDATA)) {
        try {
            Stop-DiffProcessesInDir $installDir
            Remove-Item -LiteralPath $installDir -Recurse -Force -ErrorAction Stop
        } catch {
            Write-DiffWarn "Could not remove leftover legacy files at ${installDir}: $($_.Exception.Message)"
        }
    }
}

function Get-DiffUserPath {
    try {
        $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $false)
        if ($key) {
            try {
                $value = [string]$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
                $kind = $key.GetValueKind('Path')
                return [pscustomobject]@{
                    Value = $value
                    Expand = ($kind -eq [Microsoft.Win32.RegistryValueKind]::ExpandString)
                }
            } catch {
                return [pscustomobject]@{ Value = ''; Expand = $false }
            } finally {
                $key.Close()
            }
        }
    } catch {}
    return [pscustomobject]@{ Value = ''; Expand = $false }
}

function Set-DiffUserPath {
    param([string]$Value, [bool]$Expand)
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
    try {
        $kind = if ($Expand) { [Microsoft.Win32.RegistryValueKind]::ExpandString } else { [Microsoft.Win32.RegistryValueKind]::String }
        $key.SetValue('Path', $Value, $kind)
    } finally {
        if ($key) { $key.Close() }
    }
    try {
        if (-not ('DiffNative.User32' -as [type])) {
            Add-Type -Namespace DiffNative -Name User32 -MemberDefinition '[DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);' -ErrorAction SilentlyContinue
        }
        if ('DiffNative.User32' -as [type]) {
            $result = [UIntPtr]::Zero
            [DiffNative.User32]::SendMessageTimeout([IntPtr]0xffff, 0x001A, [UIntPtr]::Zero, 'Environment', 0x0002, 5000, [ref]$result) | Out-Null
        }
    } catch {}
}

function Install-DiffCommandShim {
    param(
        [Parameter(Mandatory)][string]$StubExe,
        [switch]$NoPath
    )
    if ([string]::IsNullOrWhiteSpace($StubExe) -or -not (Test-Path -LiteralPath $StubExe -PathType Leaf)) {
        Write-DiffWarn "Skipping diff command shim (installed executable not found at $StubExe)."
        return $false
    }
    $shimDir = $script:DiffShimDir
    if ([string]::IsNullOrWhiteSpace($shimDir)) { return $false }
    New-Item -ItemType Directory -Force -Path $shimDir | Out-Null
    $shimPath = Join-Path $shimDir 'diff.cmd'
    $safeStub = $StubExe.Replace('%', '%%')
    $content = @'
@echo off
setlocal
if /I "%~1"=="update" goto update
if /I "%~1"=="uninstall" goto uninstall
if /I "%~1"=="version" goto version
if /I "%~1"=="help" goto help
if /I "%~1"=="--help" goto help
start "" "__STUB__" %*
exit /b 0
:update
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; & ([scriptblock]::Create((Invoke-WebRequest -UseBasicParsing -Uri 'https://getdiff.pages.dev/install' -Headers @{ 'User-Agent' = 'diff-cli' }).Content)) -Update"
exit /b %ERRORLEVEL%
:uninstall
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; & ([scriptblock]::Create((Invoke-WebRequest -UseBasicParsing -Uri 'https://getdiff.pages.dev/install' -Headers @{ 'User-Agent' = 'diff-cli' }).Content)) -Uninstall"
exit /b %ERRORLEVEL%
:version
set "DIFF_VER="
for /f "tokens=3" %%A in ('reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\diff-companion" /v DisplayVersion 2^>nul ^| findstr /i "DisplayVersion"') do set "DIFF_VER=%%A"
if not defined DIFF_VER for /f "tokens=3" %%A in ('reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{8E92D6F4-4B7C-4A21-9D38-3B5A2C8F11D2}_is1" /v DisplayVersion 2^>nul ^| findstr /i "DisplayVersion"') do set "DIFF_VER=%%A"
if defined DIFF_VER echo %DIFF_VER%
exit /b 0
:help
echo diff - League of Legends companion
echo Usage: diff [update ^| uninstall ^| version ^| help]
exit /b 0
'@
    $content = $content.Replace('__STUB__', $safeStub)
    [System.IO.File]::WriteAllText($shimPath, $content, [System.Text.Encoding]::ASCII)
    # PowerShell aliases `diff` to Compare-Object, so provide an unambiguous command too.
    [System.IO.File]::WriteAllText((Join-Path $shimDir 'diff-app.cmd'), $content, [System.Text.Encoding]::ASCII)

    if (-not $NoPath) {
        try {
            $pathInfo = Get-DiffUserPath
            $userPath = $pathInfo.Value
            $entries = @()
            if (-not [string]::IsNullOrWhiteSpace($userPath)) { $entries = @($userPath -split ';') }
            $present = $false
            foreach ($entry in $entries) {
                if ($entry.Trim().TrimEnd('\') -ieq $shimDir.TrimEnd('\')) { $present = $true; break }
            }
            if (-not $present) {
                $newPath = if ([string]::IsNullOrWhiteSpace($userPath)) { $shimDir } else { $shimDir + ';' + $userPath }
                Set-DiffUserPath -Value $newPath -Expand $pathInfo.Expand
                $env:Path = $shimDir + ';' + $env:Path
                Write-DiffDetail "Added $shimDir to your user PATH (open a new terminal to use 'diff-app' or 'diff.cmd')."
            }
        } catch {
            Write-DiffWarn "Could not update user PATH: $($_.Exception.Message)"
        }
    }
    return $true
}

function Remove-DiffCommandShim {
    $shimDir = $script:DiffShimDir
    if ([string]::IsNullOrWhiteSpace($shimDir)) { return }
    $shimPaths = @((Join-Path $shimDir 'diff.cmd'), (Join-Path $shimDir 'diff-app.cmd'))
    try {
        foreach ($shimPath in $shimPaths) {
            if (Test-Path -LiteralPath $shimPath) { Remove-Item -LiteralPath $shimPath -Force -ErrorAction SilentlyContinue }
        }
        if ((Test-Path -LiteralPath $shimDir) -and -not (Get-ChildItem -LiteralPath $shimDir -Force -ErrorAction SilentlyContinue)) {
            Remove-Item -LiteralPath $shimDir -Force -ErrorAction SilentlyContinue
        }
    } catch {}
    try {
        $pathInfo = Get-DiffUserPath
        if (-not [string]::IsNullOrWhiteSpace($pathInfo.Value)) {
            $kept = @()
            $changed = $false
            foreach ($entry in ($pathInfo.Value -split ';')) {
                if ([string]::IsNullOrWhiteSpace($entry)) { continue }
                if ($entry.Trim().TrimEnd('\') -ieq $shimDir.TrimEnd('\')) { $changed = $true; continue }
                $kept += $entry
            }
            if ($changed) {
                Set-DiffUserPath -Value ($kept -join ';') -Expand $pathInfo.Expand
            }
        }
    } catch {}
}

function Invoke-DiffUninstall {
    param([switch]$PurgeData)
    $installed = Get-DiffInstalledInfo
    if (-not $installed) {
        Write-DiffWarn "diff is not installed for the current user."
        return
    }
    Write-DiffStep 1 3 ("Uninstalling diff " + $installed.Version + " (" + $installed.Mode + ")")
    Stop-DiffProcessesInDir $installed.InstallDir
    if ($installed.Mode -eq 'velopack') {
        $updater = Join-Path $installed.InstallDir 'Update.exe'
        if (Test-Path -LiteralPath $updater -PathType Leaf) {
            $proc = Start-Process -FilePath $updater -ArgumentList '--uninstall --silent' -PassThru -WindowStyle Hidden -ErrorAction SilentlyContinue
            if ($proc) {
                $deadline = (Get-Date).AddSeconds(20)
                while (-not $proc.HasExited -and (Get-Date) -lt $deadline) {
                    Start-Sleep -Milliseconds 100
                    $proc.Refresh()
                }
            }
            $deadline = (Get-Date).AddSeconds(20)
            while ((Test-Path -LiteralPath $installed.InstallDir) -and (Get-Date) -lt $deadline) {
                Start-Sleep -Milliseconds 200
            }
        }
    } else {
        if (-not [string]::IsNullOrWhiteSpace($installed.Uninstaller) -and (Test-Path -LiteralPath $installed.Uninstaller -PathType Leaf)) {
            $proc = Start-Process -FilePath $installed.Uninstaller -ArgumentList @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART') -PassThru -ErrorAction SilentlyContinue
            if ($proc) { [void](Wait-DiffProcessWithSpinner -Process $proc -Message 'Removing diff...') }
            Start-Sleep -Milliseconds 500
        }
    }
    Stop-DiffProcessesInDir $installed.InstallDir
    if ((Test-Path -LiteralPath $installed.InstallDir) -and (Test-DiffPathUnderDir $installed.InstallDir $env:LOCALAPPDATA)) {
        try {
            Remove-Item -LiteralPath $installed.InstallDir -Recurse -Force -ErrorAction Stop
            Write-DiffOk "Removed installation directory: $($installed.InstallDir)"
        } catch {
            Write-DiffWarn "Could not remove $($installed.InstallDir): $($_.Exception.Message)"
        }
    }
    Remove-DiffCommandShim
    $dataDir = Join-Path $env:LOCALAPPDATA 'diff'
    if ($PurgeData) {
        if (Test-Path -LiteralPath $dataDir) {
            try {
                Remove-Item -LiteralPath $dataDir -Recurse -Force -ErrorAction Stop
                Write-DiffOk "Removed settings and cache: $dataDir"
            } catch {
                Write-DiffWarn "Could not remove ${dataDir}: $($_.Exception.Message)"
            }
        }
    } else {
        Write-DiffDetail "Settings preserved in $dataDir (use -Purge to remove them)."
    }
    Write-DiffSuccessBox "diff was uninstalled." @()
}

# Allow automated verification tests to dot-source only the helpers without running downloads.
if ($env:DIFF_INSTALLER_LIB_ONLY -eq '1') {
    return
}

Initialize-DiffConsole
Write-DiffBanner
try { [Environment]::ExitCode = 0 } catch {}
if (-not [Environment]::Is64BitOperatingSystem) {
    Write-DiffFail 'diff requires 64-bit Windows.'
    return
}
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
} catch {}

try {
    if ($Uninstall) {
        Invoke-DiffUninstall -PurgeData:$Purge
        return
    }

    Write-DiffStep 1 5 'Resolving release...'
    $release = Get-DiffReleaseInfo -RequestedVersion $Version
    $releaseSize = if ($release.SetupSize -gt 0) { Format-DiffBytes $release.SetupSize } else { 'size unknown' }
    Write-DiffOk ("Found {0} {1} ({2}, {3})" -f $AppName, $release.Tag, $release.SetupName, $releaseSize)

    $installed = Get-DiffInstalledInfo
    if ($Check) {
        if ($installed) {
            Write-DiffDetail ("Installed: v" + $installed.Version + " (" + $installed.Mode + ") at " + $installed.InstallDir)
            if ((Compare-DiffVersions $installed.Version $release.Version) -lt 0) {
                Write-DiffOk ("Update available: v" + $installed.Version + " -> v" + $release.Version)
            } else {
                Write-DiffOk ("Already up to date (v" + $installed.Version + ").")
            }
        } else {
            Write-DiffDetail 'diff is not currently installed.'
        }
        return
    }

    if ($Update -and $installed -and (Compare-DiffVersions $installed.Version $release.Version) -ge 0) {
        Write-DiffOk ("Already up to date (v" + $installed.Version + ").")
        return
    }

    if ($installed) {
        $fromVersion = if ([string]::IsNullOrWhiteSpace($installed.Version)) { 'previous version' } else { 'v' + $installed.Version }
        if ($Update) {
            Write-DiffDetail ("Updating {0} {1} -> v{2}" -f $installed.Mode, $fromVersion, $release.Version)
        } else {
            Write-DiffDetail ("Existing {0} install: {1} at {2}" -f $installed.Mode, $fromVersion, $installed.InstallDir)
        }
    }

    $stageDir = Join-Path $env:TEMP ('diff-install-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $stageDir | Out-Null
    try {
        $setupPath = Join-Path $stageDir $release.SetupName
        $sigPath = Join-Path $stageDir ($release.SetupName + '.sig')

        Write-DiffStep 2 5 ("Downloading {0}..." -f $release.SetupName)
        Invoke-DiffDownload -Uri $release.SetupSigUrl -OutFile $sigPath -NoProgress
        $envelope = Read-DiffSignatureEnvelope -SigPath $sigPath -ExpectedFileName $release.SetupName -TrustedPublicKey $EffectivePublicKey
        Invoke-DiffDownload -Uri $release.SetupUrl -OutFile $setupPath -Label 'Downloading' -ExpectedSize $envelope.Size

        Write-DiffStep 3 5 'Verifying Ed25519 signature and SHA-256 digest...'
        [void](Verify-DiffSignedArtifact -ArtifactPath $setupPath -SigPath $sigPath -ExpectedFileName $release.SetupName -TrustedPublicKey $EffectivePublicKey)
        Write-DiffOk ("Verified Ed25519 + SHA-256 ({0})" -f $release.SetupName)

        Write-DiffStep 4 5 ("Installing {0} {1}..." -f $AppName, $release.Tag)
        if ($release.Mode -eq 'velopack') {
            if ($installed) {
                if ($installed.Mode -eq 'legacy') {
                    Write-DiffDetail "Migrating legacy Inno Setup install to Velopack layout..."
                    Remove-DiffLegacyInstall -Record $installed
                } else {
                    Stop-DiffProcessesInDir $installed.InstallDir
                }
            }
            $setupArgs = '--silent'
            if (-not [string]::IsNullOrWhiteSpace($InstallDir)) {
                $setupArgs = $setupArgs + ' --installto "' + $InstallDir + '"'
            }
            $installProcess = Start-Process -FilePath $setupPath -ArgumentList $setupArgs -PassThru -ErrorAction Stop
            $installExit = Wait-DiffProcessWithSpinner -Process $installProcess -Message ("Installing {0} {1}..." -f $AppName, $release.Tag)
            if ($installExit -ne 0) {
                throw "Velopack Setup exited with code $installExit."
            }
            $installRoot = $DefaultVelopackInstallDir
            $stubPath = Join-Path $installRoot 'diff.exe'
            if (-not (Test-Path -LiteralPath $stubPath -PathType Leaf)) {
                $fallbackStub = Join-Path $installRoot 'current\diff-desktop.exe'
                if (Test-Path -LiteralPath $fallbackStub -PathType Leaf) { $stubPath = $fallbackStub }
            }
            if (-not (Test-Path -LiteralPath $stubPath -PathType Leaf)) {
                throw "Installation finished, but no diff executable was found in $installRoot."
            }
        } else {
            if ($installed -and $installed.Mode -eq 'velopack') {
                throw 'Refusing to install a legacy Inno Setup release over an existing Velopack installation.'
            }
            $legacyDir = $DefaultInstallDir
            if ($installed) { Stop-DiffProcessesInDir $installed.InstallDir }
            $installerArgs = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CLOSEAPPLICATIONS', ('/DIR="{0}"' -f $legacyDir))
            $installProcess = Start-Process -FilePath $setupPath -ArgumentList $installerArgs -PassThru -ErrorAction Stop
            $installExit = Wait-DiffProcessWithSpinner -Process $installProcess -Message ("Installing {0} {1}..." -f $AppName, $release.Tag)
            if ($installExit -ne 0) {
                throw "Installer exited with code $installExit. Existing settings in %LOCALAPPDATA%\diff were preserved."
            }
            $installRoot = $legacyDir
            $stubPath = Join-Path $installRoot 'diff-desktop.exe'
            if (-not (Test-Path -LiteralPath $stubPath -PathType Leaf)) {
                throw "Installation finished, but $stubPath was not found."
            }
        }

        Write-DiffStep 5 5 'Finalizing...'
        [void](Install-DiffCommandShim -StubExe $stubPath -NoPath:$NoPath)
        $summary = @(
            ("Version:  v{0}" -f $release.Version),
            ("Location: {0}" -f $installRoot),
            ("Settings: {0}" -f (Join-Path $env:LOCALAPPDATA 'diff\config.json'))
        )
        if (Test-Path -LiteralPath (Join-Path $script:DiffShimDir 'diff.cmd')) {
            $summary += "Command:  diff-app / diff.cmd  (update, uninstall, version; open a new terminal)"
        }
        Write-DiffSuccessBox ("{0} {1} installed." -f $AppName, $release.Tag) $summary

        if (-not $NoLaunch) {
            Write-DiffDetail ("Launching {0}..." -f $AppName)
            Start-Process -FilePath $stubPath
        }
    } finally {
        if (Test-Path -LiteralPath $stageDir) {
            Remove-Item -LiteralPath $stageDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
} catch {
    Write-DiffFail $_.Exception.Message
    try { [Environment]::ExitCode = 1 } catch {}
}
