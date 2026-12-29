<#
.SYNOPSIS
    Installs or updates the diff League of Legends companion on Windows x64.

.DESCRIPTION
    Canonical Windows bootstrap installer for diff (mirrored identically in site/install.ps1).
    Cryptographically verifies the downloaded release installer using an embedded RFC 8032
    Ed25519 verifier against the pinned release signing public key plus SHA-256 digest and
    exact byte size checks BEFORE stopping companion processes or executing the installer.
    Preserves user settings and favorites in %LOCALAPPDATA%\diff.

.EXAMPLE
    irm https://getdiff.pages.dev/install | iex

.EXAMPLE
    $env:DIFF_NO_LAUNCH = "1"; irm https://getdiff.pages.dev/install | iex
#>
[CmdletBinding()]
param(
    [string]$Version = $env:DIFF_VERSION,
    [string]$InstallDir = '',
    [string]$PublicKey = '',
    [switch]$NoLaunch
)

$ErrorActionPreference = "Stop"

if (-not $NoLaunch -and ($env:DIFF_NO_LAUNCH -eq "1" -or $env:DIFF_NO_LAUNCH -eq "true")) {
    $NoLaunch = $true
}

$Repo = "xKrysti4n/diff"
$AppName = "diff"
$DefaultInstallDir = if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    Join-Path $env:LOCALAPPDATA "Programs\diff"
} else {
    $InstallDir
}

# Pinned Ed25519 release signing public key (must match DEFAULT_UPDATE_PUBLIC_KEY in updater.rs).
$PinnedPublicKey = "RWR7tqFZjvPJDQ3U8Cq7VtBznqRXm5YmHYbIyr7gG/4WkEVDh3zT3Zxg"
$EffectivePublicKey = if ([string]::IsNullOrWhiteSpace($PublicKey)) {
    $PinnedPublicKey
} else {
    $PublicKey.Trim()
}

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
    Add-Type -TypeDefinition $source -ReferencedAssemblies 'System.Numerics'
}

function Verify-DiffSignedArtifact {
    param(
        [Parameter(Mandatory)][string]$ArtifactPath,
        [Parameter(Mandatory)][string]$SigPath,
        [Parameter(Mandatory)][string]$ExpectedFileName,
        [Parameter(Mandatory)][string]$TrustedPublicKey
    )

    if (-not (Test-Path -LiteralPath $ArtifactPath -PathType Leaf) -or -not (Test-Path -LiteralPath $SigPath -PathType Leaf)) {
        throw "Downloaded installer or signature file is missing."
    }
    if ($ExpectedFileName -match '[/\\]' -or $ExpectedFileName -like '*..*') {
        throw "Unsafe release artifact filename '$ExpectedFileName'."
    }

    $SigObj = Get-Content -LiteralPath $SigPath -Raw | ConvertFrom-Json
    if ($SigObj.version -ne 1 -or $SigObj.algorithm -cne "ed25519-sha256") {
        throw "Unsupported signature format or algorithm."
    }
    if ($SigObj.file -cne $ExpectedFileName) {
        throw "Signature file target '$($SigObj.file)' does not match '$ExpectedFileName'."
    }
    if ([string]::IsNullOrWhiteSpace($SigObj.signature)) {
        throw "Signature field is empty."
    }
    $FileInfo = Get-Item -LiteralPath $ArtifactPath
    $ExpectedSize = [int64]$SigObj.size
    if ($FileInfo.Length -le 0 -or $ExpectedSize -le 0 -or $FileInfo.Length -ne $ExpectedSize) {
        throw "Installer size mismatch (got $($FileInfo.Length) bytes, expected $ExpectedSize bytes)."
    }

    $ActualHash = (Get-FileHash -LiteralPath $ArtifactPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $ExpectedHash = ([string]$SigObj.sha256).Trim().ToLowerInvariant()
    if ($ExpectedHash.Length -ne 64 -or $ActualHash -cne $ExpectedHash) {
        throw "Installer SHA-256 digest mismatch. Existing installation was not modified."
    }

    Initialize-DiffEd25519Verifier
    $CanonicalPayload = "diff-release-v1`n$ExpectedFileName`n$ExpectedSize`n$ExpectedHash`n"
    $ValidSig = [DiffReleaseVerifier.Ed25519]::VerifySignature(
        $TrustedPublicKey,
        $CanonicalPayload,
        [string]$SigObj.signature
    )
    if (-not $ValidSig) {
        throw "Ed25519 cryptographic signature verification failed against the trusted diff release key. Refusing to execute installer."
    }
}

# Allow automated verification tests to dot-source only the verification helpers without running downloads.
if ($env:DIFF_INSTALLER_LIB_ONLY -eq "1") {
    return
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

Write-Step "2/4" "Downloading $($Asset.name) and detached Ed25519 signature..."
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

# 3. Cryptographically verify Ed25519 signature + SHA-256 + byte length before touching installed files
Write-Step "3/4" "Verifying Ed25519 signature and SHA-256 digest..."
try {
    Verify-DiffSignedArtifact -ArtifactPath $TempFile -SigPath $TempSig -ExpectedFileName $Asset.name -TrustedPublicKey $EffectivePublicKey
    Write-Ok "Verified Ed25519 signature and SHA-256 digest ($SigName)"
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

    $InstallerArgs = @("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS", "/DIR=`"$DefaultInstallDir`"")
    $Proc = Start-Process -FilePath $TempFile -ArgumentList $InstallerArgs -Wait -PassThru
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
