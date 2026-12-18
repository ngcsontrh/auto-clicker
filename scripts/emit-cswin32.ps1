<#
.SYNOPSIS
    Emits and inspects Microsoft.Windows.CsWin32 generated P/Invoke bindings for AutoClicker.Win32.

.DESCRIPTION
    Builds src/AutoClicker.Win32/AutoClicker.Win32.csproj with EmitCompilerGeneratedFiles=true
    into src/AutoClicker.Win32/obj/generated and lists generated CsWin32 source files.

.PARAMETER Configuration
    Build configuration: Debug (default) or Release.

.PARAMETER Platform
    Target platform: x64, x86, or ARM64. Defaults to the current host architecture.

.PARAMETER Symbol
    Optional substring filter to find generated files matching a Win32 API or struct name.

.PARAMETER Restore
    Force NuGet restore before building. By default uses --no-restore when project.assets.json exists.

.EXAMPLE
    .\scripts\emit-cswin32.ps1

.EXAMPLE
    .\scripts\emit-cswin32.ps1 -Symbol SendInput
#>
[CmdletBinding()]
param(
    [ValidateSet('Debug', 'Release')]
    [string]$Configuration = 'Debug',

    [ValidateSet('x64', 'x86', 'ARM64')]
    [string]$Platform = $(if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'ARM64' } else { 'x64' }),

    [string]$Symbol = '',
    [switch]$Restore
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$repoRoot = Split-Path -Parent $PSScriptRoot
$win32Dir = Join-Path $repoRoot 'src\AutoClicker.Win32'
$win32Project = Join-Path $win32Dir 'AutoClicker.Win32.csproj'
$generatedRoot = Join-Path $win32Dir 'obj\generated'
$csWin32Dir = Join-Path $generatedRoot 'Microsoft.Windows.CsWin32'
$assetsFile = Join-Path $win32Dir 'obj\project.assets.json'

$previousDotnetTelemetry = $env:DOTNET_CLI_TELEMETRY_OPTOUT
if (-not $env:DOTNET_CLI_TELEMETRY_OPTOUT) {
    $env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
}

try {
    if (Test-Path -LiteralPath $generatedRoot) {
        Remove-Item -LiteralPath $generatedRoot -Recurse -Force
    }

    $buildArgs = [System.Collections.Generic.List[string]]::new()
    $buildArgs.Add('build')
    $buildArgs.Add($win32Project)
    $buildArgs.Add('--configuration')
    $buildArgs.Add($Configuration)
    $buildArgs.Add('--no-incremental')
    $buildArgs.Add("-p:Platform=$Platform")
    $buildArgs.Add('-p:EmitCompilerGeneratedFiles=true')
    $buildArgs.Add('-p:CompilerGeneratedFilesOutputPath=obj\generated')
    $buildArgs.Add('-m:1')
    $buildArgs.Add('-nr:false')
    if (-not $Restore -and (Test-Path -LiteralPath $assetsFile -PathType Leaf)) {
        $buildArgs.Add('--no-restore')
    }

    $global:LASTEXITCODE = 0
    & dotnet @($buildArgs.ToArray())
    if ($LASTEXITCODE -ne 0) {
        throw "CsWin32 emit build failed with exit code $LASTEXITCODE."
    }

    if (-not (Test-Path -LiteralPath $csWin32Dir -PathType Container)) {
        throw "Expected generated CsWin32 directory was not found: $csWin32Dir"
    }

    $files = @(Get-ChildItem -LiteralPath $csWin32Dir -Recurse -Filter '*.cs' -File)
    if ($files.Count -eq 0) {
        throw "No generated CsWin32 .cs files were found under: $csWin32Dir"
    }

    Write-Host "Generated $($files.Count) CsWin32 file(s) in $csWin32Dir" -ForegroundColor Green

    if ($Symbol) {
        $matches = @($files | Where-Object { $_.Name -like "*$Symbol*" })
        if ($matches.Count -eq 0) {
            Write-Host "No generated files matched symbol filter '$Symbol'." -ForegroundColor Yellow
        }
        else {
            Write-Host "Matching files for '$Symbol':" -ForegroundColor Cyan
            $matches | ForEach-Object { Write-Host "  $($_.FullName)" }
        }
    }
}
finally {
    $env:DOTNET_CLI_TELEMETRY_OPTOUT = $previousDotnetTelemetry
}

exit 0
