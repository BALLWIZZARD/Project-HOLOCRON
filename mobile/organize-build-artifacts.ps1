#requires -Version 5.1
<#
.SYNOPSIS
    Copies completed release artifacts into mobile/builds/<platform>/ folders.

.DESCRIPTION
    Organizes Project Holocron release artifacts by copying them from their
    original build output locations into versioned release folders under
    mobile/builds/. Original build output locations are preserved. Debug
    executables are never copied. Existing files in destination are not
    overwritten unless -Force is specified. File integrity is verified via
    SHA-256 checksum comparison after each copy.

.PARAMETER Force
    Overwrite existing destination files if they already exist.

.PARAMETER DryRun
    Show what would be copied without actually copying anything.

.EXAMPLE
    .\organize-build-artifacts.ps1
    Copies all available release artifacts, verifying integrity, skipping
    any destination files that already exist.

.EXAMPLE
    .\organize-build-artifacts.ps1 -Force
    Copies all available release artifacts, overwriting existing destinations.

.EXAMPLE
    .\organize-build-artifacts.ps1 -DryRun
    Lists planned copy operations without writing any files.
#>
[CmdletBinding()]
param(
    [switch]$Force,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'

$scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Definition
$repoRoot   = Resolve-Path (Join-Path $scriptRoot '..')

# --- Source -> Destination mappings ---
$artifacts = @{
    'Windows EXE' = @{
        Source = Join-Path $repoRoot 'src-tauri\target\release\project_holocron.exe'
        Dest   = Join-Path $scriptRoot 'builds\windows\ProjectHolocron.exe'
        Platform = 'windows'
    }
    'Windows Setup (NSIS)' = @{
        Source = Join-Path $repoRoot 'src-tauri\target\release\bundle\nsis\Project Holocron_1.0.0_x64-setup.exe'
        Dest   = Join-Path $scriptRoot 'builds\windows\ProjectHolocron_1.0.0_x64_Setup.exe'
        Platform = 'windows'
    }
    'Android APK' = @{
        Source = Join-Path $repoRoot 'src-tauri\target\android-apk\release\project-holocron.apk'
        Dest   = Join-Path $scriptRoot 'builds\android\ProjectHolocron.apk'
        Platform = 'android'
    }
    'Android AAB' = @{
        Source = Join-Path $repoRoot 'src-tauri\target\aab\release\project-holocron.aab'
        Dest   = Join-Path $scriptRoot 'builds\android\ProjectHolocron.aab'
        Platform = 'android'
    }
}

# --- Helper functions ---

function Test-ReleaseArtifact {
    param([string]$Path)
    # Reject anything under target/debug — only release builds qualify.
    if ($Path -match '[\\/]target[\\/]debug[\\/]') {
        Write-Warning "SKIPPED (debug build): $Path"
        return $false
    }
    # Must be a file and must exist.
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $false
    }
    return $true
}

function Get-FileHashSha256 {
    param([string]$Path)
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Ensure-ParentDirectory {
    param([string]$FilePath)
    $parent = Split-Path -Parent $FilePath
    if (-not (Test-Path -LiteralPath $parent -PathType Container)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
}

# --- Main ---

Write-Host "=== Project Holocron Build Artifact Organizer ==="
Write-Host "Repo root: $repoRoot"
Write-Host "Script root: $scriptRoot"
if ($DryRun) { Write-Host "MODE: DryRun (no files will be written)" }
if ($Force)  { Write-Host "MODE: Force (existing destinations will be overwritten)" }
Write-Host ""

$summary = @{ Copied = 0; SkippedMissing = 0; SkippedExists = 0; Verified = 0; Failed = 0 }

foreach ($label in $artifacts.Keys) {
    $a = $artifacts[$label]
    $src = $a.Source
    $dst = $a.Dest

    Write-Host "[$label]"
    Write-Host "  Source: $src"

    # Validate source is a release artifact (never debug).
    if (-not (Test-ReleaseArtifact -Path $src)) {
        if (Test-Path -LiteralPath $src -PathType Leaf) {
            $summary.SkippedMissing++
            Write-Host "  STATUS: SKIPPED (debug build or invalid source)"
        } else {
            $summary.SkippedMissing++
            Write-Host "  STATUS: SKIPPED (source not found - artifact not yet built)"
        }
        Write-Host ""
        continue
    }

    # Check destination existence.
    if (Test-Path -LiteralPath $dst -PathType Leaf) {
        if ($Force) {
            Write-Host "  STATUS: DESTINATION EXISTS - will overwrite (-Force)"
        } else {
            $summary.SkippedExists++
            Write-Host "  STATUS: SKIPPED (destination exists, use -Force to overwrite)"
            Write-Host ""
            continue
        }
    }

    # Perform copy (or dry-run).
    if ($DryRun) {
        Write-Host "  DRYRUN: Would copy to $dst"
        $summary.Copied++
    } else {
        try {
            Ensure-ParentDirectory -FilePath $dst
            Copy-Item -LiteralPath $src -Destination $dst -Force:$Force
            $summary.Copied++

            # Verify integrity via SHA-256.
            $srcHash  = Get-FileHashSha256 -Path $src
            $dstHash  = Get-FileHashSha256 -Path $dst
            if ($srcHash -eq $dstHash) {
                $summary.Verified++
                Write-Host "  STATUS: COPIED + VERIFIED (SHA-256 match) -> $dst"
            } else {
                $summary.Failed++
                Write-Host "  STATUS: COPIED BUT VERIFICATION FAILED!"
                Write-Host "    Source hash : $srcHash"
                Write-Host "    Dest hash   : $dstHash"
            }
        } catch {
            $summary.Failed++
            Write-Host "  STATUS: COPY FAILED - $($_.Exception.Message)"
        }
    }
    Write-Host ""
}

# --- Summary ---
Write-Host "=== Summary ==="
Write-Host "  Copied      : $($summary.Copied)"
Write-Host "  Verified    : $($summary.Verified)"
Write-Host "  Failed      : $($summary.Failed)"
Write-Host "  Skipped (missing source) : $($summary.SkippedMissing)"
Write-Host "  Skipped (dest exists)    : $($summary.SkippedExists)"
Write-Host ""

if ($summary.Failed -gt 0) {
    Write-Host "WARNING: One or more copy/verification operations failed." -ForegroundColor Yellow
    exit 1
}

exit 0