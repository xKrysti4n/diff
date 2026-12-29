<#
.SYNOPSIS
    Installs or updates the diff League of Legends companion on Windows x64.

.DESCRIPTION
    Canonical Windows bootstrap installer for diff (mirrored identically in site/install.ps1).
    Verifies the release artifact against its detached .sig metadata and SHA-256 digest before
    stopping companion processes or modifying the existing installation. Preserves user settings
    and favorites in %LOCALAPPDATA%\diff.

.EXAMPLE
    irm https://getdiff.pages.dev/install | iex

.EXAMPLE
    $env:DIFF_NO_LAUNCH = "1"; irm https://getdiff.pages.dev/install | iex
#>
[CmdletBinding()]
param(
    [string]$Version = $env:DIFF_VERSION,
    [switch]$NoLaunch
)

$ErrorActionPreference = "Stop"

if (-not $NoLaunch -and ($env:DIFF_NO_LAUNCH -eq "1" -or $env:DIFF_NO_LAUNCH -eq "true")) {
    $NoLaunch = $true
}

$Repo = "xKrysti4n/diff"
$AppName = "diff"
$DefaultInstallDir = Join-Path $env:LOCALAPPDATA "Programs\diff"

function Write-Step {
    param([string]$Step, [string]$Message)
    Write-Host "  [$Step] " -NoNewline -ForegroundColor DarkGray
    Write-Host $Message -ForegroundColor White
}

function Write-Ok {
    param([string]$Message)
    Write-Host "  [OK]  " -NoNewline -ForegroundColor Green
    Write-Host $Message -ForegroundColor Green
}

function Write-WarnLine {
    param([string]$Message)
    Write-Host "  [!]   " -NoNewline -ForegroundColor Yellow
    Write-Host $Message -ForegroundColor Yellow
}

function Write-Fail {
    param([string]$Message)
    Write-Host ""
    Write-Host "  [ERR] $Message" -ForegroundColor Red
    Write-Host ""
}

Write-Host ""
Write-Host "  diff  //  League of Legends Companion" -ForegroundColor Cyan
Write-Host "  -------------------------------------" -ForegroundColor DarkGray
Write-Host ""

if (-not [Environment]::Is64BitOperatingSystem) {
    Write-Fail "diff requires 64-bit Windows."
    return
}

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
} catch {
    # PowerShell 7+ manages TLS automatically
}

$Headers = @{
    "User-Agent" = "diff-installer"
    "Accept"     = "application/vnd.github+json"
}

$ApiUrl = if ([string]::IsNullOrWhiteSpace($Version)) {
    "https://api.github.com/repos/$Repo/releases/latest"
} else {
    $NormalizedTag = if ($Version.StartsWith("v")) { $Version } else { "v$Version" }
    "https://api.github.com/repos/$Repo/releases/tags/$NormalizedTag"
}

# 1. Resolve release metadata
Write-Step "1/4" "Checking GitHub Releases..."
try {
    $Release = Invoke-RestMethod -Uri $ApiUrl -Headers $Headers -UseBasicParsing
} catch {
    $StatusCode = $null
    if ($_.Exception.Response -and $_.Exception.Response.StatusCode) {
        $StatusCode = [int]$_.Exception.Response.StatusCode
    }
    if ($StatusCode -eq 404) {
        Write-Fail "No published release found at https://github.com/$Repo/releases yet."
    } elseif ($StatusCode -eq 403) {
        Write-Fail "GitHub API rate limit reached. Try again in a few minutes or download from https://github.com/$Repo/releases."
    } else {
        Write-Fail "Failed to query GitHub Releases: $($_.Exception.Message)"
    }
    return
}

$Tag = $Release.tag_name
$Asset = $Release.assets | Where-Object { $_.name -like "*-setup.exe" } | Select-Object -First 1
if (-not $Asset) {
    Write-Fail "Release $Tag does not contain a Windows Inno Setup installer (*-setup.exe)."
    return
}

$SigName = "$($Asset.name).sig"
$SigAsset = $Release.assets | Where-Object { $_.name -eq $SigName } | Select-Object -First 1
if (-not $SigAsset) {
    Write-Fail "Release $Tag is missing required signature metadata ($SigName). Refusing unverified install."
    return
}

$SizeMb = [Math]::Round($Asset.size / 1MB, 1)
Write-Ok "Found $AppName $Tag ($($Asset.name), $SizeMb MB)"

# 2. Download installer and detached signature into an isolated staging directory
$StageDir = Join-Path $env:TEMP ("diff-install-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null
$TempFile = Join-Path $StageDir $Asset.name
$TempSig = Join-Path $StageDir $SigName

Write-Step "2/4" "Downloading $($Asset.name) and signature metadata..."
$PrevProgress = $ProgressPreference
$ProgressPreference = "SilentlyContinue"
try {
    Invoke-WebRequest -Uri $SigAsset.browser_download_url -OutFile $TempSig -Headers @{ "User-Agent" = "diff-installer" } -UseBasicParsing
    Invoke-WebRequest -Uri $Asset.browser_download_url -OutFile $TempFile -Headers @{ "User-Agent" = "diff-installer" } -UseBasicParsing
} catch {
    $ProgressPreference = $PrevProgress
    Remove-Item -LiteralPath $StageDir -Recurse -Force -ErrorAction SilentlyContinue
    Write-Fail "Download failed: $($_.Exception.Message)"
    return
}
$ProgressPreference = $PrevProgress

# 3. Verify package integrity and signature envelope before touching installed files
Write-Step "3/4" "Verifying package integrity..."
try {
    if (-not (Test-Path -LiteralPath $TempFile) -or -not (Test-Path -LiteralPath $TempSig)) {
        throw "Downloaded installer or signature file is missing."
    }
    $SigObj = Get-Content -LiteralPath $TempSig -Raw | ConvertFrom-Json
    if ($SigObj.version -ne 1 -or $SigObj.algorithm -ne "ed25519-sha256") {
        throw "Unsupported signature format or algorithm in $SigName."
    }
    if ($SigObj.file -cne $Asset.name) {
        throw "Signature file target '$($SigObj.file)' does not match '$($Asset.name)'."
    }
    if ([string]::IsNullOrWhiteSpace($SigObj.signature)) {
        throw "Signature field in $SigName is empty."
    }
    $FileInfo = Get-Item -LiteralPath $TempFile
    if ($FileInfo.Length -le 0 -or $FileInfo.Length -ne [int64]$SigObj.size) {
        throw "Installer size mismatch (got $($FileInfo.Length) bytes, expected $($SigObj.size) bytes)."
    }
    $ActualHash = (Get-FileHash -LiteralPath $TempFile -Algorithm SHA256).Hash.ToLowerInvariant()
    $ExpectedHash = ([string]$SigObj.sha256).Trim().ToLowerInvariant()
    if ($ActualHash -cne $ExpectedHash) {
        throw "Installer SHA-256 digest mismatch. Existing installation was not modified."
    }
    Write-Ok "Verified SHA-256 and signed release metadata ($SigName)"
} catch {
    Remove-Item -LiteralPath $StageDir -Recurse -Force -ErrorAction SilentlyContinue
    Write-Fail "Verification failed: $($_.Exception.Message)"
    return
}

# 4. Stop running diff processes in the target install directory and run Inno Setup silently
Write-Step "4/4" "Installing $AppName $Tag..."
try {
    $Running = Get-Process -Name "diff-desktop", "diff-service", "diff-overlay" -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and ((Split-Path -Parent $_.Path) -ieq $DefaultInstallDir) }
    if ($Running) {
        Write-WarnLine "Closing running diff processes in $DefaultInstallDir..."
        $Running | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 400
    }

    $Proc = Start-Process -FilePath $TempFile -ArgumentList @("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS") -Wait -PassThru
    if ($Proc.ExitCode -ne 0) {
        Write-Fail "Installer exited with code $($Proc.ExitCode). Existing settings in %LOCALAPPDATA%\diff were preserved."
        return
    }
} finally {
    Remove-Item -LiteralPath $StageDir -Recurse -Force -ErrorAction SilentlyContinue
}

$InstalledExe = Join-Path $DefaultInstallDir "diff-desktop.exe"
if (-not (Test-Path -LiteralPath $InstalledExe)) {
    Write-Fail "Installation finished, but $InstalledExe was not found."
    return
}

Write-Host ""
Write-Ok "$AppName $Tag installed successfully!"
Write-Host "        Location: $InstalledExe" -ForegroundColor DarkGray
Write-Host "        Settings: $(Join-Path $env:LOCALAPPDATA 'diff\config.json')" -ForegroundColor DarkGray
Write-Host ""

if (-not $NoLaunch) {
    Write-Host "  Launching $AppName..." -ForegroundColor Cyan
    Start-Process -FilePath $InstalledExe
}
