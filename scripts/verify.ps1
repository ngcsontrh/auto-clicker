<#
.SYNOPSIS
    Canonical verification harness for the AutoClicker repository.

.DESCRIPTION
    Builds AutoClicker.slnx (Win32, Desktop WinUI 3 + WinUIAnalyzer, and Tests),
    runs the xUnit v3 Microsoft.Testing.Platform unit tests, and optionally
    verifies CsWin32 source generation, NativeAOT Release publishing, and
    WinApp CLI UI smoke tests.

.PARAMETER Configuration
    Build configuration: Debug (default) or Release.

.PARAMETER Platform
    Target platform: x64, x86, or ARM64. Defaults to the current host architecture (ARM64 or x64).

.PARAMETER NoRestore
    Skip NuGet restore during build (passes --no-restore).

.PARAMETER SkipTests
    Skip running AutoClicker.Win32.Tests.

.PARAMETER TreatWarningsAsErrors
    Treat compiler and analyzer warnings as errors (-p:TreatWarningsAsErrors=true).

.PARAMETER IncludeCsWin32Emit
    Also verify Microsoft.Windows.CsWin32 generated P/Invoke files via scripts/emit-cswin32.ps1.

.PARAMETER IncludeAotPublish
    Also run a self-contained NativeAOT Release publish for src/AutoClicker.Desktop.

.PARAMETER IncludeUiTests
    Also run scripts/ui-smoke.ps1 against the WinUI 3 app via WinApp CLI.

.PARAMETER UiTarget
    Execution target for -IncludeUiTests: local (default) or sandbox.

.PARAMETER Sequential
    Build sequentially without MSBuild node reuse (-m:1 -nr:false). Helpful in constrained environments.

.EXAMPLE
    .\scripts\verify.ps1

.EXAMPLE
    .\scripts\verify.ps1 -Configuration Release -Platform x64 -TreatWarningsAsErrors

.EXAMPLE
    .\scripts\verify.ps1 -Configuration Release -IncludeCsWin32Emit -IncludeAotPublish
#>
[CmdletBinding()]
param(
    [ValidateSet('Debug', 'Release')]
    [string]$Configuration = 'Debug',

    [ValidateSet('x64', 'x86', 'ARM64')]
    [string]$Platform = $(if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'ARM64' } else { 'x64' }),

    [switch]$NoRestore,
    [switch]$SkipTests,
    [switch]$TreatWarningsAsErrors,
    [switch]$IncludeCsWin32Emit,
    [switch]$IncludeAotPublish,
    [switch]$IncludeUiTests,

    [ValidateSet('local', 'sandbox')]
    [string]$UiTarget = 'local',

    [switch]$Sequential
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$repoRoot = Split-Path -Parent $PSScriptRoot
$solutionPath = Join-Path $repoRoot 'AutoClicker.slnx'
$desktopProject = Join-Path $repoRoot 'src\AutoClicker.Desktop\AutoClicker.Desktop.csproj'
$updaterProject = Join-Path $repoRoot 'src\AutoClicker.Updater\AutoClicker.Updater.csproj'
$win32Project = Join-Path $repoRoot 'src\AutoClicker.Win32\AutoClicker.Win32.csproj'
$testsProject = Join-Path $repoRoot 'tests\AutoClicker.Win32.Tests\AutoClicker.Win32.Tests.csproj'
$updaterTestsProject = Join-Path $repoRoot 'tests\AutoClicker.Updater.Tests\AutoClicker.Updater.Tests.csproj'
$nativeMethodsPath = Join-Path $repoRoot 'src\AutoClicker.Win32\NativeMethods.txt'

$previousDotnetTelemetry = $env:DOTNET_CLI_TELEMETRY_OPTOUT
$previousMtpTelemetry = $env:TESTINGPLATFORM_TELEMETRY_OPTOUT
if (-not $env:DOTNET_CLI_TELEMETRY_OPTOUT) {
    $env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
}
if (-not $env:TESTINGPLATFORM_TELEMETRY_OPTOUT) {
    $env:TESTINGPLATFORM_TELEMETRY_OPTOUT = '1'
}

$stepResults = [System.Collections.Generic.List[object]]::new()
$overallStopwatch = [System.Diagnostics.Stopwatch]::StartNew()

function Invoke-Step {
    param(
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][scriptblock]$Action
    )

    Write-Host ""
    Write-Host "==> $Name" -ForegroundColor Cyan
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    try {
        & $Action
        $sw.Stop()
        $stepResults.Add([pscustomobject]@{
            Step     = $Name
            Status   = 'PASS'
            Duration = ('{0:N2}s' -f $sw.Elapsed.TotalSeconds)
            Detail   = ''
        })
        Write-Host "[PASS] $Name ($('{0:N2}s' -f $sw.Elapsed.TotalSeconds))" -ForegroundColor Green
    }
    catch {
        $sw.Stop()
        $detail = $_.Exception.Message
        $stepResults.Add([pscustomobject]@{
            Step     = $Name
            Status   = 'FAIL'
            Duration = ('{0:N2}s' -f $sw.Elapsed.TotalSeconds)
            Detail   = $detail
        })
        Write-Host "[FAIL] $Name ($('{0:N2}s' -f $sw.Elapsed.TotalSeconds)): $detail" -ForegroundColor Red
        throw
    }
}

function Invoke-NativeChecked {
    param(
        [Parameter(Mandatory)][string]$FilePath,
        [string[]]$Arguments = @()
    )

    $global:LASTEXITCODE = 0
    if ($Arguments.Count -gt 0) {
        & $FilePath @Arguments
    }
    else {
        & $FilePath
    }
    $exitCode = $global:LASTEXITCODE
    if ($exitCode -ne 0) {
        throw "Command failed (exit $exitCode): $FilePath $($Arguments -join ' ')"
    }
}

$failed = $false

try {
    Write-Host "AutoClicker Verification Harness" -ForegroundColor White
    Write-Host "  Repo:          $repoRoot"
    Write-Host "  Configuration: $Configuration"
    Write-Host "  Platform:      $Platform"

    Invoke-Step -Name 'Preflight checks' -Action {
        $dotnetCmd = Get-Command dotnet -ErrorAction SilentlyContinue
        if (-not $dotnetCmd) {
            throw 'dotnet CLI was not found on PATH.'
        }

        $dotnetVersion = (& dotnet --version)
        if ($LASTEXITCODE -ne 0) {
            throw 'Failed to query dotnet --version.'
        }
        Write-Host "  .NET SDK: $dotnetVersion"

        foreach ($requiredPath in @($solutionPath, $desktopProject, $updaterProject, $win32Project, $testsProject, $updaterTestsProject, $nativeMethodsPath)) {
            if (-not (Test-Path -LiteralPath $requiredPath -PathType Leaf)) {
                throw "Missing required project file: $requiredPath"
            }
        }
    }

    Invoke-Step -Name "Build solution ($Configuration | $Platform)" -Action {
        $buildArgs = [System.Collections.Generic.List[string]]::new()
        $buildArgs.Add('build')
        $buildArgs.Add($solutionPath)
        $buildArgs.Add('--configuration')
        $buildArgs.Add($Configuration)
        $buildArgs.Add("-p:Platform=$Platform")
        if ($NoRestore) {
            $buildArgs.Add('--no-restore')
        }
        if ($TreatWarningsAsErrors) {
            $buildArgs.Add('-p:TreatWarningsAsErrors=true')
        }
        if ($Sequential) {
            $buildArgs.Add('-m:1')
            $buildArgs.Add('-nr:false')
        }

        Invoke-NativeChecked -FilePath 'dotnet' -Arguments $buildArgs.ToArray()
    }

    if ($SkipTests) {
        $stepResults.Add([pscustomobject]@{
            Step     = 'Unit tests (AutoClicker.Win32.Tests)'
            Status   = 'SKIP'
            Duration = '0.00s'
            Detail   = 'Skipped via -SkipTests'
        })
    }
    else {
        Invoke-Step -Name 'Unit tests (AutoClicker.Win32.Tests)' -Action {
            $testBinRoot = Join-Path $repoRoot "tests\AutoClicker.Win32.Tests\bin\$Platform\$Configuration"
            $testExe = $null
            if (Test-Path -LiteralPath $testBinRoot -PathType Container) {
                $testExe = Get-ChildItem -LiteralPath $testBinRoot -Recurse -Filter 'AutoClicker.Win32.Tests.exe' -File |
                    Select-Object -First 1
            }

            if ($null -ne $testExe) {
                Write-Host "  Running MTP test executable: $($testExe.FullName)"
                Invoke-NativeChecked -FilePath $testExe.FullName -Arguments @()
            }
            else {
                $testArgs = @(
                    'test',
                    '--project', $testsProject,
                    '--configuration', $Configuration,
                    '--no-build',
                    "-p:Platform=$Platform"
                )
                Invoke-NativeChecked -FilePath 'dotnet' -Arguments $testArgs
            }
        }

        Invoke-Step -Name 'Unit tests (AutoClicker.Updater.Tests)' -Action {
            $updaterTestBinRoot = Join-Path $repoRoot "tests\AutoClicker.Updater.Tests\bin\$Platform\$Configuration"
            $updaterTestExe = $null
            if (Test-Path -LiteralPath $updaterTestBinRoot -PathType Container) {
                $updaterTestExe = Get-ChildItem -LiteralPath $updaterTestBinRoot -Recurse -Filter 'AutoClicker.Updater.Tests.exe' -File |
                    Select-Object -First 1
            }

            if ($null -ne $updaterTestExe) {
                Write-Host "  Running MTP test executable: $($updaterTestExe.FullName)"
                Invoke-NativeChecked -FilePath $updaterTestExe.FullName -Arguments @()
            }
            else {
                $updaterTestArgs = @(
                    'test',
                    '--project', $updaterTestsProject,
                    '--configuration', $Configuration,
                    '--no-build',
                    "-p:Platform=$Platform"
                )
                Invoke-NativeChecked -FilePath 'dotnet' -Arguments $updaterTestArgs
            }
        }
    }

    if ($IncludeCsWin32Emit) {
        Invoke-Step -Name 'Verify CsWin32 generated bindings' -Action {
            $emitScript = Join-Path $PSScriptRoot 'emit-cswin32.ps1'
            & $emitScript -Configuration $Configuration -Platform $Platform
            if ($LASTEXITCODE -ne 0) {
                throw "emit-cswin32.ps1 failed with exit code $LASTEXITCODE"
            }
        }
    }

    if ($IncludeAotPublish) {
        Invoke-Step -Name "NativeAOT Release publish ($Platform)" -Action {
            $rid = "win-$($Platform.ToLowerInvariant())"
            $publishDir = Join-Path $repoRoot "artifacts\verify-publish-$($Platform.ToLowerInvariant())"
            if (Test-Path -LiteralPath $publishDir) {
                Remove-Item -LiteralPath $publishDir -Recurse -Force
            }

            $publishArgs = [System.Collections.Generic.List[string]]::new()
            $publishArgs.Add('publish')
            $publishArgs.Add($desktopProject)
            $publishArgs.Add('--configuration')
            $publishArgs.Add('Release')
            $publishArgs.Add('--runtime')
            $publishArgs.Add($rid)
            $publishArgs.Add('--self-contained')
            $publishArgs.Add('true')
            $publishArgs.Add('--output')
            $publishArgs.Add($publishDir)
            $publishArgs.Add("-p:Platform=$Platform")
            if ($NoRestore) {
                $publishArgs.Add('--no-restore')
            }
            if ($Sequential) {
                $publishArgs.Add('-m:1')
                $publishArgs.Add('-nr:false')
            }

            Invoke-NativeChecked -FilePath 'dotnet' -Arguments $publishArgs.ToArray()

            $publishedExe = Join-Path $publishDir 'AutoClicker.exe'
            if (-not (Test-Path -LiteralPath $publishedExe -PathType Leaf)) {
                throw "Expected NativeAOT output was not produced: $publishedExe"
            }
            $sizeMb = [Math]::Round((Get-Item -LiteralPath $publishedExe).Length / 1MB, 2)
            Write-Host "  Produced: $publishedExe ($sizeMb MB)"

            $updaterPublishArgs = [System.Collections.Generic.List[string]]::new()
            $updaterPublishArgs.Add('publish')
            $updaterPublishArgs.Add($updaterProject)
            $updaterPublishArgs.Add('--configuration')
            $updaterPublishArgs.Add('Release')
            $updaterPublishArgs.Add('--runtime')
            $updaterPublishArgs.Add($rid)
            $updaterPublishArgs.Add('--self-contained')
            $updaterPublishArgs.Add('true')
            $updaterPublishArgs.Add('--output')
            $updaterPublishArgs.Add($publishDir)
            $updaterPublishArgs.Add("-p:Platform=$Platform")
            if ($NoRestore) {
                $updaterPublishArgs.Add('--no-restore')
            }
            if ($Sequential) {
                $updaterPublishArgs.Add('-m:1')
                $updaterPublishArgs.Add('-nr:false')
            }

            Invoke-NativeChecked -FilePath 'dotnet' -Arguments $updaterPublishArgs.ToArray()

            $publishedUpdaterExe = Join-Path $publishDir 'AutoClicker.Updater.exe'
            if (-not (Test-Path -LiteralPath $publishedUpdaterExe -PathType Leaf)) {
                throw "Expected NativeAOT updater output was not produced: $publishedUpdaterExe"
            }
            $updaterSizeMb = [Math]::Round((Get-Item -LiteralPath $publishedUpdaterExe).Length / 1MB, 2)
            Write-Host "  Produced: $publishedUpdaterExe ($updaterSizeMb MB)"
        }
    }

    if ($IncludeUiTests) {
        Invoke-Step -Name "WinUI 3 UI smoke tests ($UiTarget)" -Action {
            $uiScript = Join-Path $PSScriptRoot 'ui-smoke.ps1'
            & $uiScript -Target $UiTarget
            if ($LASTEXITCODE -ne 0) {
                throw "ui-smoke.ps1 failed with exit code $LASTEXITCODE"
            }
        }
    }
}
catch {
    $failed = $true
}
finally {
    $overallStopwatch.Stop()
    $env:DOTNET_CLI_TELEMETRY_OPTOUT = $previousDotnetTelemetry
    $env:TESTINGPLATFORM_TELEMETRY_OPTOUT = $previousMtpTelemetry
}

Write-Host ""
Write-Host "=== Verification Summary ($('{0:N2}s' -f $overallStopwatch.Elapsed.TotalSeconds)) ===" -ForegroundColor White
$stepResults | Format-Table -AutoSize Step, Status, Duration, Detail | Out-Host

if ($failed) {
    exit 1
}

exit 0
