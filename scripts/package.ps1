[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^\d+\.\d+\.\d+(-[A-Za-z0-9.-]+)?$')]
    [string]$Version,
    [switch]$PortableOnly,
    [switch]$Sign
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$dist = Join-Path $root 'dist'
$manifest = Join-Path $root 'installer/diff.iss'
$spec = Get-Content -LiteralPath $manifest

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
New-Item -ItemType Directory -Force -Path $dist | Out-Null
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

if ($Sign) {
    $signer = Join-Path $root 'target/release/diff-sign.exe'
    if (!(Test-Path -LiteralPath $signer -PathType Leaf)) {
        throw "Missing signing tool $signer (build with cargo build-bundle)"
    }
    $artifacts = @($zip)
    if (!$PortableOnly) {
        $artifacts = @($installerPath, $zip)
    }
    foreach ($artifact in $artifacts) {
        & $signer sign $artifact
        if ($LASTEXITCODE -ne 0) { throw "Failed to sign $artifact" }
        & $signer verify $artifact "$artifact.sig"
        if ($LASTEXITCODE -ne 0) { throw "Failed to verify signature for $artifact" }
    }
}

Write-Output "Verified $zip"
