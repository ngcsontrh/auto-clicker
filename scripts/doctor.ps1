<#
.SYNOPSIS
    Checks local toolchain and repository harness readiness for AutoClicker.

.DESCRIPTION
    Verifies .NET SDK, WinApp CLI, Developer Mode, NativeAOT C++ build tools,
    Windows Sandbox availability (when WinApp CLI is accessible), and required
    repository harness files.

.EXAMPLE
    .\scripts\doctor.ps1
#>
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$repoRoot = Split-Path -Parent $PSScriptRoot
$checks = [System.Collections.Generic.List[object]]::new()

function Add-Check {
    param(
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][ValidateSet('OK', 'WARN', 'FAIL')][string]$Status,
        [Parameter(Mandatory)][string]$Detail
    )

    $checks.Add([pscustomobject]@{
        Check  = $Name
        Status = $Status
        Detail = $Detail
    })
}

# 1. .NET SDK
$dotnetCmd = Get-Command dotnet -ErrorAction SilentlyContinue
if (-not $dotnetCmd) {
    Add-Check -Name '.NET SDK' -Status 'FAIL' -Detail 'dotnet CLI not found on PATH.'
}
else {
    $previousTelemetry = $env:DOTNET_CLI_TELEMETRY_OPTOUT
    if (-not $env:DOTNET_CLI_TELEMETRY_OPTOUT) {
        $env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
    }
    try {
        $versionText = (& dotnet --version 2>&1) | Out-String
        $versionText = $versionText.Trim()
        if ($LASTEXITCODE -ne 0) {
            Add-Check -Name '.NET SDK' -Status 'FAIL' -Detail "dotnet --version failed: $versionText"
        }
        elseif ($versionText -match '^(\d+)\.') {
            $major = [int]$Matches[1]
            if ($major -ge 11) {
                Add-Check -Name '.NET SDK' -Status 'OK' -Detail "v$versionText (matches net11.0 TFM)"
            }
            else {
                Add-Check -Name '.NET SDK' -Status 'WARN' -Detail "v$versionText found; Directory.Build.props targets net11.0"
            }
        }
        else {
            Add-Check -Name '.NET SDK' -Status 'OK' -Detail $versionText
        }
    }
    finally {
        $env:DOTNET_CLI_TELEMETRY_OPTOUT = $previousTelemetry
    }
}

# 2. WinApp CLI
$winappCmd = Get-Command winapp -ErrorAction SilentlyContinue
$winappCallable = $false
if (-not $winappCmd) {
    Add-Check -Name 'WinApp CLI' -Status 'WARN' -Detail 'winapp not found on PATH (needed for winapp run / devtools / ui).'
}
else {
    try {
        $winappVer = (& winapp --version 2>&1) | Out-String
        $winappVer = $winappVer.Trim()
        if ($LASTEXITCODE -eq 0) {
            $winappCallable = $true
            Add-Check -Name 'WinApp CLI' -Status 'OK' -Detail $winappVer
        }
        else {
            Add-Check -Name 'WinApp CLI' -Status 'WARN' -Detail "Found at $($winappCmd.Source), but execution returned exit $LASTEXITCODE."
        }
    }
    catch {
        Add-Check -Name 'WinApp CLI' -Status 'WARN' -Detail "Found at $($winappCmd.Source), but could not execute in current environment ($($_.Exception.Message))."
    }
}

# 3. Developer Mode
try {
    $regPath = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock'
    $value = Get-ItemPropertyValue -Path $regPath -Name 'AllowDevelopmentWithoutDevLicense' -ErrorAction Stop
    if ($value -eq 1) {
        Add-Check -Name 'Developer Mode' -Status 'OK' -Detail 'Enabled (AllowDevelopmentWithoutDevLicense = 1)'
    }
    else {
        Add-Check -Name 'Developer Mode' -Status 'WARN' -Detail 'Disabled. Enable Settings -> System -> For developers for packaged WinUI 3 runs.'
    }
}
catch {
    Add-Check -Name 'Developer Mode' -Status 'WARN' -Detail 'Could not read Developer Mode registry key in current environment.'
}

# 4. MSVC C++ Build Tools (for NativeAOT)
$vcDetected = ''
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (Test-Path -LiteralPath $vswhere -PathType Leaf) {
    try {
        $vcPath = (& $vswhere -latest -prerelease -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null) | Out-String
        $vcPath = $vcPath.Trim()
        if ($vcPath) {
            $vcDetected = $vcPath
        }
    }
    catch {
        # Fall through to filesystem probe
    }
}

if (-not $vcDetected) {
    $vsRoots = @($env:ProgramFiles, ${env:ProgramFiles(x86)}) |
        Where-Object { $_ } |
        ForEach-Object { Join-Path $_ 'Microsoft Visual Studio' } |
        Where-Object { Test-Path -LiteralPath $_ -PathType Container }

    foreach ($vsRoot in $vsRoots) {
        $msvcDirs = @(Get-ChildItem -Path (Join-Path $vsRoot '*\*\VC\Tools\MSVC') -Directory -ErrorAction SilentlyContinue)
        if ($msvcDirs.Count -gt 0) {
            $vcDetected = $msvcDirs[0].FullName
            break
        }
    }
}

if ($vcDetected) {
    Add-Check -Name 'MSVC C++ Tools (NativeAOT)' -Status 'OK' -Detail $vcDetected
}
else {
    Add-Check -Name 'MSVC C++ Tools (NativeAOT)' -Status 'WARN' -Detail 'VC++ x86/x64 build tools not detected (required for Release NativeAOT publish).'
}

# 5. Windows Sandbox (read-only query if WinApp CLI works)
if ($winappCallable) {
    try {
        $snapshotRaw = (& winapp target snapshot sandbox --json 2>&1) | Out-String
        if ($LASTEXITCODE -eq 0 -and $snapshotRaw.Trim()) {
            Add-Check -Name 'Windows Sandbox' -Status 'OK' -Detail 'winapp target snapshot sandbox succeeded.'
        }
        else {
            Add-Check -Name 'Windows Sandbox' -Status 'WARN' -Detail 'No active Sandbox target reported (optional; local UI target still works).'
        }
    }
    catch {
        Add-Check -Name 'Windows Sandbox' -Status 'WARN' -Detail 'Unable to query Windows Sandbox snapshot.'
    }
}

# 6. Repository harness files
$requiredRepoFiles = @(
    'AutoClicker.slnx',
    'Directory.Build.props',
    'Directory.Packages.props',
    'global.json',
    '.editorconfig',
    'AGENTS.md',
    'CLAUDE.md',
    '.github\copilot-instructions.md',
    '.github\workflows\ci.yml',
    '.github\workflows\release.yml',
    'scripts\verify.ps1',
    'scripts\emit-cswin32.ps1',
    'scripts\ui-smoke.ps1',
    'scripts\doctor.ps1',
    'src\AutoClicker.Desktop\AutoClicker.Desktop.csproj',
    'src\AutoClicker.Desktop\Package.appxmanifest',
    'src\AutoClicker.Win32\AutoClicker.Win32.csproj',
    'src\AutoClicker.Win32\NativeMethods.txt',
    'src\AutoClicker.Win32\NativeMethods.json',
    'tests\AutoClicker.Win32.Tests\AutoClicker.Win32.Tests.csproj'
)

$missingFiles = @($requiredRepoFiles | Where-Object { -not (Test-Path -LiteralPath (Join-Path $repoRoot $_) -PathType Leaf) })
if ($missingFiles.Count -eq 0) {
    Add-Check -Name 'Repository Harness Files' -Status 'OK' -Detail "All $($requiredRepoFiles.Count) canonical files present."
}
else {
    Add-Check -Name 'Repository Harness Files' -Status 'FAIL' -Detail "Missing: $($missingFiles -join ', ')"
}

$skillsDir = Join-Path $repoRoot '.agents\skills'
if (Test-Path -LiteralPath $skillsDir -PathType Container) {
    $skillCount = @(Get-ChildItem -LiteralPath $skillsDir -Directory).Count
    Add-Check -Name 'Agent Skills (.agents/skills)' -Status 'OK' -Detail "$skillCount skill(s) installed."
}
else {
    Add-Check -Name 'Agent Skills (.agents/skills)' -Status 'WARN' -Detail '.agents/skills directory not found.'
}

Write-Host ""
Write-Host "AutoClicker Harness Doctor" -ForegroundColor White
$checks | Format-Table -AutoSize Check, Status, Detail | Out-Host

$hasFailure = @($checks | Where-Object { $_.Status -eq 'FAIL' }).Count -gt 0
if ($hasFailure) {
    exit 1
}

exit 0
