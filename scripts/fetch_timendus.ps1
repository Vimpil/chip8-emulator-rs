#Requires -Version 5.1
<#
.SYNOPSIS
Fetches the Timendus CHIP-8 test suite into a gitignored local store.

.DESCRIPTION
Downloads the exact Timendus chip8-test-suite release assets into
tests\roms\timendus\<release> and verifies each file against a pinned
SHA-256 hash before keeping it.

The release version and every expected hash are hard-coded below, so the
script is deterministic: whatever GitHub serves, only files whose SHA-256
matches the pinned value ever end up in the store. The Timendus suite is
GPL-3.0 licensed and is intentionally NOT tracked by git (see
THIRD_PARTY_NOTICES.md); run this script on a machine with network access
once, then carry on offline.

.PARAMETER Force
Re-download and re-verify assets even when a verified copy already exists.

.PARAMETER VerifyOnly
Check the pinned SHA-256 of every file already present in the store without
touching the network. Fails (non-zero exit) if any file is missing or does
not match its expected hash.

.EXAMPLE
powershell -ExecutionPolicy Bypass -File scripts\fetch_timendus.ps1

.EXAMPLE
powershell -ExecutionPolicy Bypass -File scripts\fetch_timendus.ps1 -VerifyOnly
#>
[CmdletBinding()]
param(
    [switch]$Force,
    [switch]$VerifyOnly
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

# ----------------------------------------------------------------------------
# Version pin
# ----------------------------------------------------------------------------
# Exact upstream release tag. Updating the suite means changing this tag AND
# the expected hashes below, then re-running the script to re-verify.
$Release = "v4.2"
$ReleaseUrl = "https://github.com/Timendus/chip8-test-suite/releases/download/$Release"

# Name -> expected SHA-256, pinned from the v4.2 tagged release assets.
$Assets = @(
    @{ Name = "1-chip8-logo.ch8";  Sha256 = "15f7fb887ea4cb8e40615bb20b0cfd993ef55ca84c535c8c8f3fafa8bf129724" },
    @{ Name = "2-ibm-logo.ch8";    Sha256 = "00072a250d2f7ccaa3ecc0182bac73e63c168abab96d7ea2df5eba6a4da49067" },
    @{ Name = "3-corax+.ch8";      Sha256 = "1c7e14eae14d6d5e1e47693804110354cbc4081defe4e6e5d9167c25ffc7b4b0" },
    @{ Name = "4-flags.ch8";       Sha256 = "f00ddadd37bc878473de0c8f16faecf9985dea39036a3a796d551bc9fec47cfa" },
    @{ Name = "5-quirks.ch8";      Sha256 = "d839350268a3e73c7a16562b3d23c85aa1b92a567f5f61bd6727b1ea44635679" },
    @{ Name = "6-keypad.ch8";      Sha256 = "558902b0e406bb97dc808c16d55abf493706598246e3c77aea9d9401063169c9" },
    @{ Name = "7-beep.ch8";        Sha256 = "bb8eb25fbfb7520af47d084b9e222914c308d6eec37c10435efa732894cb41c5" },
    @{ Name = "8-scrolling.ch8";   Sha256 = "3f43507c45a949e5b014445853205dd1f36bb532cf25baa22209b7c300c596d7" }
)

# ----------------------------------------------------------------------------
# Paths
# ----------------------------------------------------------------------------
$RepoRoot = Split-Path -Parent $PSScriptRoot
$StoreDir = Join-Path $RepoRoot (Join-Path (Join-Path "tests" "roms") (Join-Path "timendus" $Release))

function Get-Sha256 {
    param([string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Assert-Verified {
    param($Asset, [string]$Path)

    $actual = Get-Sha256 -Path $Path
    if ($actual -ne $Asset.Sha256) {
        throw "expected $($Asset.Sha256), got $actual"
    }
}

function Invoke-VerifyOnly {
    Write-Host "Verifying $($Assets.Count) Timendus asset(s) in $StoreDir (no network access)."
    $missing = @()

    foreach ($asset in $Assets) {
        $path = Join-Path $StoreDir $asset.Name
        if (-not (Test-Path -LiteralPath $path)) {
            Write-Host "MISSING $($asset.Name)"
            $missing += $asset.Name
            continue
        }
        try {
            Assert-Verified $asset $path
            Write-Host "OK      $($asset.Name)"
        }
        catch {
            Write-Host "FAILED  $($asset.Name): $($_.Exception.Message)"
            throw
        }
    }

    if ($missing.Count -gt 0) {
        throw "missing $($missing.Count) file(s) in ${StoreDir}: $($missing -join ', '). Run the script without -VerifyOnly to download them."
    }

    Write-Host "All $($Assets.Count) assets match their pinned SHA-256 hashes."
    exit 0
}

if ($VerifyOnly) {
    Invoke-VerifyOnly
}

# Speed up PS 5.1 file downloads (progress rendering is the bottleneck).
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = `
    [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

New-Item -ItemType Directory -Force -Path $StoreDir | Out-Null
Write-Host "Fetching Timendus chip8-test-suite $Release from:"
Write-Host "  $ReleaseUrl"
Write-Host "into: $StoreDir"

foreach ($asset in $Assets) {
    $dest = Join-Path $StoreDir $asset.Name

    if ((Test-Path -LiteralPath $dest) -and -not $Force) {
        try {
            Assert-Verified $asset $dest
            Write-Host "verified existing file  $($asset.Name)"
            continue
        }
        catch {
            throw "existing file '$($asset.Name)' failed hash check ($($_.Exception.Message)). Delete it or run with -Force to re-download."
        }
    }

    $url = "$ReleaseUrl/$($asset.Name.Replace('+', [Uri]::EscapeDataString('+')))"
    $tmp = "$dest.tmp"
    Write-Host "downloading  $($asset.Name)"

    try {
        Invoke-WebRequest -Uri $url -OutFile $tmp -UseBasicParsing
    }
    catch {
        Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
        throw "download of '$($asset.Name)' failed: $($_.Exception.Message)"
    }

    try {
        Assert-Verified $asset $tmp
    }
    catch {
        Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
        throw "downloaded '$($asset.Name)' failed hash verification ($($_.Exception.Message)); file removed. Refusing to install an unverified asset."
    }

    Move-Item -LiteralPath $tmp -Destination $dest -Force
    Write-Host "verified & stored  $($asset.Name)"
}

Write-Host ""
Write-Host "Done. All $($Assets.Count) Timendus $Release assets verified against pinned hashes."
Write-Host "Note: Timendus chip8-test-suite is GPL-3.0 licensed and is NOT tracked by git."
Write-Host "See THIRD_PARTY_NOTICES.md for license and attribution details."
exit 0