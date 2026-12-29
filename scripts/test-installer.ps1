[CmdletBinding()]
param(
    [string]$SignerPath = ''
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$failures = New-Object System.Collections.Generic.List[string]
$passed = 0

function Assert-True {
    param([bool]$Condition, [string]$Message)
    if ($Condition) {
        $script:passed++
    } else {
        $script:failures.Add($Message)
        Write-Host "FAIL: $Message" -ForegroundColor Red
    }
}

function Assert-Equal {
    param($Expected, $Actual, [string]$Message)
    if ($Expected -eq $Actual) {
        $script:passed++
    } else {
        $script:failures.Add("$Message (expected '$Expected', got '$Actual')")
        Write-Host "FAIL: $Message (expected '$Expected', got '$Actual')" -ForegroundColor Red
    }
}

function Assert-Throws {
    param([scriptblock]$Action, [string]$Message)
    $threw = $false
    try {
        & $Action | Out-Null
    } catch {
        $threw = $true
    }
    Assert-True $threw $Message
}

$rootInstall = Get-FileHash -LiteralPath (Join-Path $root 'install.ps1') -Algorithm SHA256
$siteInstall = Get-FileHash -LiteralPath (Join-Path $root 'site/install.ps1') -Algorithm SHA256
Assert-Equal $rootInstall.Hash $siteInstall.Hash 'install.ps1 and site/install.ps1 must be identical'

$env:DIFF_INSTALLER_LIB_ONLY = '1'
. (Join-Path $root 'install.ps1')
Remove-Item Env:DIFF_INSTALLER_LIB_ONLY

Assert-Equal '14.6 MB' (Format-DiffBytes 15300000) 'Format-DiffBytes formats MiB'
Assert-Equal '512.0 KB' (Format-DiffBytes 524288) 'Format-DiffBytes formats KiB'
$bar = Get-DiffProgressBar 50 20
Assert-Equal 20 $bar.Length 'progress bar width'
Assert-Equal '##########----------' $bar 'progress bar half filled'
Assert-Equal '------------------------' (Get-DiffProgressBar -10 24) 'progress bar clamps low'
Assert-Equal '########################' (Get-DiffProgressBar 140 24) 'progress bar clamps high'
Assert-True (Test-DiffSafeFileName 'diff-companion-win-Setup.exe') 'safe filename accepted'
Assert-True (-not (Test-DiffSafeFileName '..\evil.exe')) 'path traversal rejected'
Assert-True (-not (Test-DiffSafeFileName 'a/b.exe')) 'slash rejected'
Assert-True (-not (Test-DiffSafeFileName '')) 'empty filename rejected'
Assert-True ((Compare-DiffVersions '0.3.0' '0.3.1') -lt 0) 'patch comparison'
Assert-True ((Compare-DiffVersions '0.4.0' '0.3.9') -gt 0) 'minor comparison'
Assert-True ((Compare-DiffVersions 'v1.0.0' '1.0.0') -eq 0) 'v prefix ignored'
Assert-True ((Compare-DiffVersions '0.4.0-beta.1' '0.4.0') -lt 0) 'prerelease lower than release'

$manifest = [pscustomobject]@{
    version = '0.4.0'
    tag = 'v0.4.0'
    publishedAt = '2026-12-29T12:00:00Z'
    setup = [pscustomobject]@{ name = 'diff-companion-win-Setup.exe'; size = 30123456; sha256 = 'abc' }
    portable = [pscustomobject]@{ name = 'diff-companion-win-Portable.zip'; size = 22123456 }
}
$release = ConvertFrom-DiffReleaseManifest -Manifest $manifest
Assert-Equal 'velopack' $release.Mode 'manifest selects Velopack mode'
Assert-Equal '0.4.0' $release.Version 'manifest version'
Assert-Equal 'https://github.com/xKrysti4n/diff/releases/download/v0.4.0/diff-companion-win-Setup.exe' $release.SetupUrl 'setup URL built from tag'
Assert-Equal 'https://github.com/xKrysti4n/diff/releases/download/v0.4.0/diff-companion-win-Setup.exe.sig' $release.SetupSigUrl 'setup signature URL'
Assert-Equal 30123456 $release.SetupSize 'setup size copied'
Assert-Throws { ConvertFrom-DiffReleaseManifest -Manifest ([pscustomobject]@{ version = '0.4.0'; tag = 'v0.5.0' }) } 'mismatched tag rejected'
Assert-Throws { ConvertFrom-DiffReleaseManifest -Manifest ([pscustomobject]@{ version = '0.4.0'; tag = 'v0.4.0'; setup = @{ name = '../evil.exe' } }) } 'unsafe asset name rejected'

$tmp = Join-Path $env:TEMP ('diff-test-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
try {
    $shimDir = Join-Path $tmp 'bin'
    $script:DiffShimDir = $shimDir
    $fakeStub = Join-Path $tmp 'diff.exe'
    [IO.File]::WriteAllText($fakeStub, 'stub')
    Assert-True (Install-DiffCommandShim -StubExe $fakeStub -NoPath) 'shim created'
    $shim = Join-Path $shimDir 'diff.cmd'
    Assert-True (Test-Path -LiteralPath $shim -PathType Leaf) 'diff.cmd exists'
    Assert-True (Test-Path -LiteralPath (Join-Path $shimDir 'diff-app.cmd') -PathType Leaf) 'diff-app.cmd exists'
    $content = [IO.File]::ReadAllText($shim)
    Assert-True ($content.Contains($fakeStub)) 'shim points at installed stub'
    Assert-True ($content.Contains('if /I "%~1"=="update" goto update')) 'shim has update command'
    Assert-True ($content.Contains('if /I "%~1"=="uninstall" goto uninstall')) 'shim has uninstall command'
    Assert-True ($content.Contains('if /I "%~1"=="version" goto version')) 'shim has version command'
    Assert-True ($content.Contains('if not defined DIFF_VER')) 'shim version prefers Velopack registry entry'

    $fakeLegacy = Join-Path $tmp 'legacy-diff'
    New-Item -ItemType Directory -Force -Path $fakeLegacy | Out-Null
    [IO.File]::WriteAllText((Join-Path $fakeLegacy 'diff-desktop.exe'), 'legacy-stub')
    Remove-DiffLegacyInstall -Record ([pscustomobject]@{
        InstallDir = $fakeLegacy
        Uninstaller = (Join-Path $fakeLegacy 'unins000.exe')
    })
    Assert-True (-not (Test-Path -LiteralPath $fakeLegacy)) 'legacy fallback cleanup removes leftover install directory'

    $signer = if (-not [string]::IsNullOrWhiteSpace($SignerPath)) {
        $SignerPath
    } else {
        Join-Path $root 'target/release/diff-sign.exe'
    }
    if (Test-Path -LiteralPath $signer -PathType Leaf) {
        $rng = [Security.Cryptography.RandomNumberGenerator]::Create()
        $seed = New-Object byte[] 32
        $rng.GetBytes($seed)
        $env:DIFF_TEST_SIGNING_KEY = [Convert]::ToBase64String($seed)
        $pubKey = (& $signer pubkey --key-env DIFF_TEST_SIGNING_KEY).Trim()
        Assert-True (-not [string]::IsNullOrWhiteSpace($pubKey)) 'test signing key derived public key'

        $artifact = Join-Path $tmp 'demo-setup.exe'
        [IO.File]::WriteAllText($artifact, 'synthetic installer payload for verification tests')
        & $signer sign $artifact --key-env DIFF_TEST_SIGNING_KEY | Out-Null
        $sig = "$artifact.sig"
        Assert-True (Test-Path -LiteralPath $sig -PathType Leaf) 'diff-sign wrote signature envelope'

        $envelope = Read-DiffSignatureEnvelope -SigPath $sig -ExpectedFileName 'demo-setup.exe' -TrustedPublicKey $pubKey
        $artifactLength = [int64](Get-Item -LiteralPath $artifact).Length
        Assert-Equal $artifactLength $envelope.Size 'signature envelope size'
        $verified = Verify-DiffSignedArtifact -ArtifactPath $artifact -SigPath $sig -ExpectedFileName 'demo-setup.exe' -TrustedPublicKey $pubKey
        Assert-Equal $envelope.Sha256 $verified.Sha256 'artifact SHA-256 verified'

        Assert-Throws {
            Verify-DiffSignedArtifact -ArtifactPath $artifact -SigPath $sig -ExpectedFileName 'other.exe' -TrustedPublicKey $pubKey
        } 'filename binding enforced'

        $tampered = Join-Path $tmp 'tampered.exe'
        [IO.File]::WriteAllText($tampered, 'synthetic installer payload for verification tests!')
        Copy-Item -LiteralPath $sig -Destination "$tampered.sig"
        Assert-Throws {
            Verify-DiffSignedArtifact -ArtifactPath $tampered -SigPath "$tampered.sig" -ExpectedFileName 'demo-setup.exe' -TrustedPublicKey $pubKey
        } 'size mismatch rejected'
        Assert-Throws {
            Verify-DiffSignedArtifact -ArtifactPath $artifact -SigPath $sig -ExpectedFileName 'demo-setup.exe' -TrustedPublicKey 'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'
        } 'wrong trusted key rejected'

        $otherArtifact = Join-Path $tmp 'other.bin'
        [IO.File]::WriteAllText($otherArtifact, 'another payload')
        $otherKeySeed = New-Object byte[] 32
        $rng.GetBytes($otherKeySeed)
        $env:DIFF_TEST_OTHER_KEY = [Convert]::ToBase64String($otherKeySeed)
        & $signer sign $otherArtifact --key-env DIFF_TEST_OTHER_KEY | Out-Null
        Assert-Throws {
            Verify-DiffSignedArtifact -ArtifactPath $otherArtifact -SigPath "$otherArtifact.sig" -ExpectedFileName 'other.bin' -TrustedPublicKey $pubKey
        } 'foreign signing key rejected'
        Remove-Item Env:DIFF_TEST_OTHER_KEY -ErrorAction SilentlyContinue

        $manifestScript = Join-Path $root 'scripts/generate-release-manifest.ps1'
        $portable = Join-Path $tmp 'demo-portable.zip'
        [IO.File]::WriteAllText($portable, 'portable zip bytes')
        $manifestPath = Join-Path $tmp 'latest.json'
        & $manifestScript -Version '0.4.0' -SetupPath $artifact -PortablePath $portable -OutputPath $manifestPath -PublishedAt '2026-12-29T12:00:00Z' | Out-Null
        $parsed = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
        Assert-Equal '0.4.0' $parsed.version 'generated manifest version'
        Assert-Equal 'v0.4.0' $parsed.tag 'generated manifest tag'
        $artifactHash = (Get-FileHash -LiteralPath $artifact -Algorithm SHA256).Hash.ToLowerInvariant()
        Assert-Equal $artifactHash $parsed.setup.sha256 'generated manifest setup hash'
        Assert-Equal $artifactLength $parsed.setup.size 'generated manifest setup size'
        Assert-Throws {
            & $manifestScript -Version '0.4.0' -SetupPath $artifact -PortablePath $portable -OutputPath $manifestPath -Tag 'v0.5.0' | Out-Null
        } 'manifest script rejects mismatched tag'
        $roundTrip = ConvertFrom-DiffReleaseManifest -Manifest $parsed
        Assert-Equal 'https://github.com/xKrysti4n/diff/releases/download/v0.4.0/demo-setup.exe' $roundTrip.SetupUrl 'generated manifest round trip'
        Remove-Item Env:DIFF_TEST_SIGNING_KEY -ErrorAction SilentlyContinue
    } else {
        Write-Host "Skipping signature tests (missing $signer; build cargo build-bundle first)." -ForegroundColor Yellow
    }
} finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

if ($failures.Count -gt 0) {
    Write-Host "`n$($failures.Count) test(s) failed, $passed passed." -ForegroundColor Red
    foreach ($failure in $failures) { Write-Host "  - $failure" -ForegroundColor Red }
    exit 1
}
Write-Host "All $passed installer checks passed." -ForegroundColor Green
