[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^\d+\.\d+\.\d+(-[A-Za-z0-9.-]+)?$')]
    [string]$Version,
    [switch]$PortableOnly,
    [switch]$Sign,
    [string]$AzureTrustedSignFile = $env:DIFF_AZURE_SIGN_FILE,
    [string]$SignParams = $env:DIFF_SIGN_PARAMS,
    [string]$PublishedAt = $env:RELEASE_PUBLISHED_AT
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $root 'dist'
$velopackDir = Join-Path $dist 'velopack'
$manifest = Join-Path $root 'installer/diff.iss'
$spec = Get-Content -LiteralPath $manifest

function Resolve-DiffVpkPath {
    if (-not [string]::IsNullOrWhiteSpace($env:VPK_EXE) -and (Test-Path -LiteralPath $env:VPK_EXE -PathType Leaf)) {
        return $env:VPK_EXE
    }
    foreach ($candidate in @('vpk.exe', 'vpk')) {
        $command = Get-Command $candidate -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($command -and $command.Source) { return $command.Source }
    }
    $toolPath = Join-Path $env:USERPROFILE '.dotnet\tools\vpk.exe'
    if (Test-Path -LiteralPath $toolPath -PathType Leaf) { return $toolPath }
    throw 'Velopack CLI (vpk) was not found. Install .NET 8 SDK and run: dotnet tool install -g vpk --version 1.2.161 (or set VPK_EXE).'
}

# Verify install.ps1 and site/install.ps1 remain unified.
$rootInstall = Get-FileHash -LiteralPath (Join-Path $root 'install.ps1') -Algorithm SHA256
$siteInstall = Get-FileHash -LiteralPath (Join-Path $root 'site/install.ps1') -Algorithm SHA256
if ($rootInstall.Hash -cne $siteInstall.Hash) {
    throw 'install.ps1 and site/install.ps1 differ; keep them identical'
}

$names = 'diff-desktop.exe', 'diff-service.exe', 'diff-overlay.exe'
$files = foreach ($name in $names) {
    $file = Get-Item -LiteralPath (Join-Path $root "target/release/$name")
    if (!$file.Length) { throw "Empty binary $name" }
    $source = 'Source: "..\target\release\' + $name + '"; DestDir: "{app}"'
    if (!($spec | Where-Object { $_.StartsWith($source) })) { throw "Missing installer entry for $name" }
    $file.FullName
}
New-Item -ItemType Directory -Force -Path $dist, $velopackDir | Out-Null
foreach ($staleSig in @(
    "$dist/diff-$Version-setup.exe.sig",
    "$dist/diff-$Version-windows-x86_64-portable.zip.sig",
    (Join-Path $velopackDir 'diff-companion-win-Setup.exe.sig'),
    (Join-Path $velopackDir 'diff-companion-win-Portable.zip.sig'),
    (Join-Path $velopackDir 'releases.win.json.sig')
)) {
    if (Test-Path -LiteralPath $staleSig) { Remove-Item -LiteralPath $staleSig -Force -ErrorAction SilentlyContinue }
}

# --- Legacy Inno Setup artifacts (kept for transition from existing Inno installs) ---
$installerPath = "$dist/diff-$Version-setup.exe"
if (!$PortableOnly) {
    $compiler = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    $iscc = @(
        $compiler.Source
        "$env:LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe"
        "C:/Program Files (x86)/Inno Setup 6/ISCC.exe"
    ) | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
    if (!$iscc) { throw 'Install Inno Setup 6 or add ISCC.exe to PATH' }
    & $iscc "/DAppVersion=$Version" $manifest
    if ($LASTEXITCODE -ne 0) { throw "ISCC exited with $LASTEXITCODE" }
    if (!(Get-Item -LiteralPath $installerPath).Length) { throw 'Empty installer' }
}
$zip = "$dist/diff-$Version-windows-x86_64-portable.zip"
Compress-Archive -LiteralPath $files -DestinationPath $zip -Force
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead($zip)
try {
    if (Compare-Object $names $archive.Entries.FullName -CaseSensitive) { throw 'Unexpected ZIP contents' }
    foreach ($path in $files) {
        $file = Get-Item -LiteralPath $path
        if ($archive.GetEntry($file.Name).Length -ne $file.Length) { throw "Invalid ZIP entry $path" }
    }
} finally {
    $archive.Dispose()
}

# --- Velopack release (signed feed, delta updates, one-click installer, portable) ---
$vpk = Resolve-DiffVpkPath
$stageDir = Join-Path $env:TEMP ('diff-velopack-stage-' + [Guid]::NewGuid().ToString('N'))
$releaseNotesPath = $null
$azureMetadataPath = $null
try {
    New-Item -ItemType Directory -Force -Path $stageDir | Out-Null
    foreach ($path in $files) { Copy-Item -LiteralPath $path -Destination $stageDir -Force }

    $releaseNotes = $null
    $changelogPath = Join-Path $root 'CHANGELOG.md'
    if (Test-Path -LiteralPath $changelogPath -PathType Leaf) {
        $changelog = Get-Content -LiteralPath $changelogPath -Raw
        $pattern = "(?ms)^##\s+(?:v)?" + [regex]::Escape($Version) + "\s*\r?\n(.*?)(?=^##\s+|\z)"
        $match = [regex]::Match($changelog, $pattern)
        if ($match.Success) {
            $releaseNotes = $match.Groups[1].Value.Trim()
            if (-not [string]::IsNullOrWhiteSpace($releaseNotes)) {
                $releaseNotesPath = Join-Path $env:TEMP ('diff-release-notes-' + [Guid]::NewGuid().ToString('N') + '.md')
                [IO.File]::WriteAllText($releaseNotesPath, ($releaseNotes + "`n"), (New-Object System.Text.UTF8Encoding($false)))
            }
        }
    }

    # Remove stale artifacts for the same version so re-running the packer is deterministic.
    Get-ChildItem -LiteralPath $velopackDir -File -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -like "diff-companion-$Version-*" } |
        ForEach-Object { Remove-Item -LiteralPath $_.FullName -Force -ErrorAction SilentlyContinue }

    $vpkArgs = @(
        'pack',
        '--packId', 'diff-companion',
        '--packVersion', $Version,
        '--packDir', $stageDir,
        '--mainExe', 'diff-desktop.exe',
        '--runtime', 'win-x64',
        '--packTitle', 'diff',
        '--packAuthors', 'diff contributors',
        '--icon', (Join-Path $root 'assets\icons\icon.ico'),
        '--shortcuts', 'Desktop,StartMenuRoot',
        '--outputDir', $velopackDir,
        '--channel', 'win',
        '--delta', 'BestSpeed'
    )
    $splashPath = Join-Path $root 'assets\installer-splash.gif'
    if (-not (Test-Path -LiteralPath $splashPath -PathType Leaf)) {
        $splashPath = Join-Path $root 'assets\installer-splash.png'
    }
    if (Test-Path -LiteralPath $splashPath -PathType Leaf) {
        $vpkArgs += @('--splashImage', $splashPath, '--splashProgressColor', '#66E5B2')
    }
    if ($releaseNotesPath) {
        $vpkArgs += @('--releaseNotes', $releaseNotesPath)
    }

    $effectiveAzureFile = $AzureTrustedSignFile
    if ([string]::IsNullOrWhiteSpace($effectiveAzureFile)) {
        $endpoint = $env:DIFF_AZURE_SIGNING_ENDPOINT
        $account = $env:DIFF_AZURE_SIGNING_ACCOUNT
        $profile = $env:DIFF_AZURE_SIGNING_PROFILE
        if (-not [string]::IsNullOrWhiteSpace($endpoint) -and -not [string]::IsNullOrWhiteSpace($account) -and -not [string]::IsNullOrWhiteSpace($profile)) {
            $azureMetadataPath = Join-Path $env:TEMP ('diff-azure-signing-' + [Guid]::NewGuid().ToString('N') + '.json')
            $metadata = [ordered]@{
                Endpoint = $endpoint.Trim()
                CodeSigningAccountName = $account.Trim()
                CertificateProfileName = $profile.Trim()
            }
            [IO.File]::WriteAllText($azureMetadataPath, ($metadata | ConvertTo-Json), (New-Object System.Text.UTF8Encoding($false)))
            $effectiveAzureFile = $azureMetadataPath
        }
    }
    if (-not [string]::IsNullOrWhiteSpace($effectiveAzureFile)) {
        if (-not (Test-Path -LiteralPath $effectiveAzureFile -PathType Leaf)) {
            throw "Azure Trusted Signing metadata file not found: $effectiveAzureFile"
        }
        $vpkArgs += @('--azureTrustedSignFile', $effectiveAzureFile)
    } elseif (-not [string]::IsNullOrWhiteSpace($SignParams)) {
        $vpkArgs += @('--signParams', $SignParams)
    }

    Write-Output "Packing Velopack release $Version..."
    & $vpk @vpkArgs
    if ($LASTEXITCODE -ne 0) { throw "vpk pack failed with exit code $LASTEXITCODE" }

    $velopackSetup = Join-Path $velopackDir 'diff-companion-win-Setup.exe'
    $velopackPortable = Join-Path $velopackDir 'diff-companion-win-Portable.zip'
    $velopackFeed = Join-Path $velopackDir 'releases.win.json'
    $velopackFull = Join-Path $velopackDir "diff-companion-$Version-full.nupkg"
    foreach ($requiredPath in @($velopackSetup, $velopackPortable, $velopackFeed, $velopackFull)) {
        if (-not (Test-Path -LiteralPath $requiredPath -PathType Leaf) -or (Get-Item -LiteralPath $requiredPath).Length -le 0) {
            throw "Missing or empty Velopack artifact: $requiredPath"
        }
    }
    $feed = Get-Content -LiteralPath $velopackFeed -Raw | ConvertFrom-Json
    $matchingRelease = @($feed.Assets | Where-Object {
        $_.PackageId -eq 'diff-companion' -and $_.Type -eq 'Full' -and $_.Version -eq $Version -and $_.SHA256 -match '^[0-9A-Fa-f]{64}$' -and $_.Size -gt 0
    })
    if ($matchingRelease.Count -lt 1) {
        throw "Velopack release feed does not contain a valid full entry for diff-companion $Version"
    }
} finally {
    if ($stageDir -and (Test-Path -LiteralPath $stageDir)) { Remove-Item -LiteralPath $stageDir -Recurse -Force -ErrorAction SilentlyContinue }
    if ($releaseNotesPath -and (Test-Path -LiteralPath $releaseNotesPath)) { Remove-Item -LiteralPath $releaseNotesPath -Force -ErrorAction SilentlyContinue }
    if ($azureMetadataPath -and (Test-Path -LiteralPath $azureMetadataPath)) { Remove-Item -LiteralPath $azureMetadataPath -Force -ErrorAction SilentlyContinue }
}

if ($Sign) {
    $signer = Join-Path $root 'target/release/diff-sign.exe'
    if (!(Test-Path -LiteralPath $signer -PathType Leaf)) {
        throw "Missing signing tool $signer (build with cargo build-bundle)"
    }
    $artifacts = @($zip)
    if (!$PortableOnly) {
        $artifacts = @($installerPath, $zip)
    }
    $artifacts += @($velopackSetup, $velopackPortable, $velopackFeed)
    foreach ($artifact in $artifacts) {
        & $signer sign $artifact
        if ($LASTEXITCODE -ne 0) { throw "Failed to sign $artifact" }
        & $signer verify $artifact "$artifact.sig"
        if ($LASTEXITCODE -ne 0) { throw "Failed to verify signature for $artifact" }
    }
}

# Generate the public release manifest consumed by install.ps1 and the website.
$latestManifestPath = Join-Path $dist 'latest.json'
$manifestScript = Join-Path $root 'scripts/generate-release-manifest.ps1'
$manifestParams = @{
    Version = $Version
    SetupPath = $velopackSetup
    PortablePath = $velopackPortable
    OutputPath = $latestManifestPath
}
if (-not [string]::IsNullOrWhiteSpace($PublishedAt)) {
    $manifestParams.PublishedAt = $PublishedAt
}
& $manifestScript @manifestParams | Out-Null
if (-not (Test-Path -LiteralPath $latestManifestPath -PathType Leaf)) {
    throw "Failed to generate $latestManifestPath"
}

Write-Output "Verified $zip"
Write-Output "Packed Velopack release in $velopackDir"
Write-Output "Wrote release manifest $latestManifestPath"
