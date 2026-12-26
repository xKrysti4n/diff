<#
.SYNOPSIS
    Installs or updates the diff League of Legends companion on Windows.

.EXAMPLE
    irm https://raw.githubusercontent.com/xKrysti4n/diff/main/install.ps1 | iex

.EXAMPLE
    $env:DIFF_NO_LAUNCH = "1"; irm https://raw.githubusercontent.com/xKrysti4n/diff/main/install.ps1 | iex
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
    $Asset = $Release.assets | Where-Object { $_.name -like "*.exe" } | Select-Object -First 1
}

if (-not $Asset) {
    Write-Fail "Release $Tag does not contain a Windows installer (.exe)."
    return
}

$SizeMb = [Math]::Round($Asset.size / 1MB, 1)
Write-Ok "Found $AppName $Tag ($($Asset.name), $SizeMb MB)"

# 2. Stop running instances so files are not locked during install/upgrade
Write-Step "2/4" "Checking for running instances..."
$Running = Get-Process -Name "diff", "diff-overlay" -ErrorAction SilentlyContinue
if ($Running) {
    Write-WarnLine "Closing running diff processes before installing..."
    $Running | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 600
}

# 3. Download NSIS installer
$TempFile = Join-Path $env:TEMP $Asset.name
Write-Step "3/4" "Downloading $($Asset.name)..."

$PrevProgress = $ProgressPreference
$ProgressPreference = "SilentlyContinue"
try {
    Invoke-WebRequest -Uri $Asset.browser_download_url -OutFile $TempFile -Headers @{ "User-Agent" = "diff-installer" } -UseBasicParsing
} catch {
    $ProgressPreference = $PrevProgress
    Write-Fail "Download failed: $($_.Exception.Message)"
    return
}
$ProgressPreference = $PrevProgress

if (-not (Test-Path $TempFile)) {
    Write-Fail "Installer file was not saved to $TempFile."
    return
}

# 4. Run NSIS installer silently (currentUser mode, no admin prompt)
Write-Step "4/4" "Installing $AppName $Tag..."
try {
    $Proc = Start-Process -FilePath $TempFile -ArgumentList "/S" -Wait -PassThru
    if ($Proc.ExitCode -ne 0) {
        Write-Fail "Installer exited with code $($Proc.ExitCode)."
        return
    }
} finally {
    Remove-Item -Path $TempFile -Force -ErrorAction SilentlyContinue
}

# Locate installed binary
$CandidatePaths = @(
    (Join-Path $env:LOCALAPPDATA "diff\diff.exe"),
    (Join-Path $env:LOCALAPPDATA "Programs\diff\diff.exe")
)
$InstalledExe = $CandidatePaths | Where-Object { Test-Path $_ } | Select-Object -First 1

Write-Host ""
Write-Ok "$AppName $Tag installed successfully!"
if ($InstalledExe) {
    Write-Host "        Location: $InstalledExe" -ForegroundColor DarkGray
}
Write-Host "        Future updates will download and install automatically." -ForegroundColor DarkGray
Write-Host ""

if (-not $NoLaunch -and $InstalledExe) {
    Write-Host "  Launching $AppName..." -ForegroundColor Cyan
    Start-Process -FilePath $InstalledExe
}
