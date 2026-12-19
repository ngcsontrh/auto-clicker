<#
.SYNOPSIS
    Automated WinUI 3 UI smoke and AutomationId accessibility test harness for AutoClicker.

.DESCRIPTION
    Launches src/AutoClicker.Desktop/AutoClicker.Desktop.csproj via WinApp CLI (`winapp run`),
    verifies core MainPage AutomationIds, exercises safe non-destructive UI interactions,
    audits interactive controls for missing AutomationIds, captures screenshots, and writes
    structured results to test-results.json.

    Follows the WinApp UI testing harness contract in .agents/skills/winui-ui-testing/SKILL.md.

.PARAMETER Target
    Execution target: local (default) or sandbox (Windows Sandbox).

.PARAMETER AppPid
    Optional existing app PID to attach to instead of launching a new instance.
    Requires -AppScope matching -Target.

.PARAMETER AppScope
    Scope of an existing -AppPid: local or sandbox.

.PARAMETER WorkflowId
    Optional WINAPP_UI_WORKFLOW_ID for coordinating multiple WinApp UI commands.

.PARAMETER ArtifactDirectory
    Directory where screenshots and test-results.json are written.

.PARAMETER KeepRunning
    Leave a newly launched app instance running after the test batch completes.

.EXAMPLE
    .\scripts\ui-smoke.ps1 -Target local

.EXAMPLE
    .\scripts\ui-smoke.ps1 -Target sandbox
#>
[CmdletBinding()]
param(
    [ValidateSet('sandbox', 'local')]
    [string]$Target = 'local',

    [int]$AppPid = 0,

    [ValidateSet('sandbox', 'local')]
    [string]$AppScope,

    [ValidateNotNullOrEmpty()]
    [string]$WorkflowId = [guid]::NewGuid().ToString('N'),

    [string]$ArtifactDirectory = '',
    [switch]$KeepRunning
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$repoRoot = Split-Path -Parent $PSScriptRoot
$desktopProject = Join-Path $repoRoot 'src\AutoClicker.Desktop\AutoClicker.Desktop.csproj'

if (-not $ArtifactDirectory) {
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    $shortId = $WorkflowId.Substring(0, [Math]::Min(8, $WorkflowId.Length))
    $ArtifactDirectory = Join-Path $repoRoot "artifacts\ui-smoke\$stamp-$shortId"
}

$scopeArgs = @(if ($Target -eq 'sandbox') { '--on'; 'sandbox' })
$previousWorkflowId = $env:WINAPP_UI_WORKFLOW_ID
$env:WINAPP_UI_WORKFLOW_ID = $WorkflowId

$results = [System.Collections.Generic.List[object]]::new()
$screenshots = [System.Collections.Generic.List[string]]::new()
$uiStarted = $false
$launchedByScript = $false
$hwnd = ''

function Invoke-WinAppChecked {
    param([Parameter(Mandatory)][string[]]$Arguments)

    $global:LASTEXITCODE = $null
    $output = @(& winapp @Arguments)
    $code = $global:LASTEXITCODE
    if ($null -eq $code -or $code -ne 0) {
        throw "winapp $($Arguments -join ' ') failed (exit $code). $($output -join "`n")"
    }
    $output
}

function Invoke-Ui {
    param(
        [Parameter(Mandatory)][string[]]$Arguments,
        [string]$Window = ''
    )

    $selector = if ($Window) { @('-w', $Window) } else { @('-a', "$AppPid") }
    Invoke-WinAppChecked (@('ui') + $Arguments + $scopeArgs + $selector)
}

function Test-UI {
    param(
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][scriptblock]$Script
    )

    try {
        & $Script | Out-Null
        $results.Add([ordered]@{ name = $Name; status = 'PASS' })
        Write-Host "[PASS] $Name" -ForegroundColor Green
    }
    catch {
        $results.Add([ordered]@{ name = $Name; status = 'FAIL'; detail = "$_" })
        Write-Host "[FAIL] $Name - $_" -ForegroundColor Red
    }
}

function Save-Screenshot {
    param([Parameter(Mandatory)][string]$Name)

    $path = Join-Path $ArtifactDirectory $Name
    if (Test-Path -LiteralPath $path) {
        throw "Choose a new evidence path: $path"
    }
    Invoke-Ui @('screenshot', '--output', $path) -Window $hwnd | Out-Null
    if (-not (Test-Path -LiteralPath $path -PathType Leaf) -or (Get-Item -LiteralPath $path).Length -eq 0) {
        throw "Screenshot was not delivered to the host: $path"
    }
    $screenshots.Add($path)
}

try {
    if (-not (Get-Command winapp -ErrorAction SilentlyContinue)) {
        throw 'winapp CLI was not found on PATH. Run scripts/doctor.ps1 or see .agents/skills/winui-setup/SKILL.md.'
    }

    $ArtifactDirectory = [System.IO.Path]::GetFullPath($ArtifactDirectory)
    New-Item -ItemType Directory -Force -Path $ArtifactDirectory | Out-Null

    if ($AppPid -lt 0) {
        throw 'AppPid must be positive, or zero to launch.'
    }

    if ($AppPid -gt 0) {
        if ($AppScope -ne $Target) {
            throw 'Reusing a PID requires matching -AppScope and -Target from the same live target.'
        }
    }
    else {
        $launchOutput = Invoke-WinAppChecked (@('run', $desktopProject) + $scopeArgs + @('--detach', '--json'))
        $launch = ($launchOutput -join "`n") | ConvertFrom-Json
        if ($launch.Error -or -not $launch.ProcessId -or [int]$launch.ProcessId -le 0) {
            throw "No app ProcessId returned by winapp run. $($launch.Error)"
        }
        $AppPid = [int]$launch.ProcessId
        $launchedByScript = $true

        if ($Target -eq 'sandbox' -and
            ($launch.ProcessScope -ne 'sandbox' -or $launch.UiTargetArgs -ne "--on sandbox -a $AppPid")) {
            throw 'Launch response is missing the expected Sandbox ProcessScope / UiTargetArgs pair.'
        }
        if ($Target -eq 'local' -and $launch.ProcessScope -and $launch.ProcessScope -ne 'local') {
            throw 'Launch response belongs to a different target.'
        }
    }

    $uiStarted = $true
    $windows = @(Invoke-Ui @('list-windows', '--json') | ConvertFrom-Json)
    $main = $windows |
        Where-Object { $_.hwnd -and $_.hwnd -ne '0' -and $_.title -ne 'PopupHost' } |
        Select-Object -First 1
    if (-not $main) {
        throw 'No AutoClicker window found in the selected target.'
    }
    $hwnd = [string]$main.hwnd

    Test-UI 'Initial screenshot delivered' {
        Save-Screenshot '01-initial.png'
    }

    Test-UI 'Core controls are present' {
        $requiredControls = @(
            'HoursNumberBox',
            'MinutesNumberBox',
            'SecondsNumberBox',
            'MillisecondsNumberBox',
            'RandomOffsetCheckBox',
            'RandomOffsetNumberBox',
            'MouseButtonComboBox',
            'ClickTypeComboBox',
            'RepeatFixedRadioButton',
            'RepeatCountNumberBox',
            'RepeatUntilStoppedRadioButton',
            'CurrentPositionRadioButton',
            'PickLocationRadioButton',
            'PickLocationButton',
            'CursorXNumberBox',
            'CursorYNumberBox',
            'HotkeySettingButton',
            'ThemeModeComboBox',
            'LanguageComboBox',
            'CheckUpdatesButton',
            'StartStopButton'
        )
        foreach ($controlId in $requiredControls) {
            Invoke-Ui @('wait-for', $controlId, '-t', '3000')
        }
    }

    Test-UI 'Random offset checkbox toggles RandomOffsetNumberBox enabled state' {
        $initialEnabled = (Invoke-Ui @('get-property', 'RandomOffsetNumberBox', 'IsEnabled', '--json') | ConvertFrom-Json)
        $wasEnabled = [string]$initialEnabled.value -eq 'True'
        $expectedAfterToggle = if ($wasEnabled) { 'False' } else { 'True' }

        Invoke-Ui @('invoke', 'RandomOffsetCheckBox')
        Invoke-Ui @('wait-for', 'RandomOffsetNumberBox', '-p', 'IsEnabled', '--value', $expectedAfterToggle, '-t', '2000')

        # Restore original state
        Invoke-Ui @('invoke', 'RandomOffsetCheckBox')
        $restoredExpected = if ($wasEnabled) { 'True' } else { 'False' }
        Invoke-Ui @('wait-for', 'RandomOffsetNumberBox', '-p', 'IsEnabled', '--value', $restoredExpected, '-t', '2000')
    }

    Test-UI 'Cursor position radio buttons toggle coordinate inputs' {
        Invoke-Ui @('invoke', 'PickLocationRadioButton')
        Invoke-Ui @('wait-for', 'CursorXNumberBox', '-p', 'IsEnabled', '--value', 'True', '-t', '2000')
        Invoke-Ui @('wait-for', 'CursorYNumberBox', '-p', 'IsEnabled', '--value', 'True', '-t', '2000')
        Save-Screenshot '02-selected-location.png'

        Invoke-Ui @('invoke', 'CurrentPositionRadioButton')
        Invoke-Ui @('wait-for', 'CursorXNumberBox', '-p', 'IsEnabled', '--value', 'False', '-t', '2000')
        Invoke-Ui @('wait-for', 'CursorYNumberBox', '-p', 'IsEnabled', '--value', 'False', '-t', '2000')
    }

    Test-UI 'Interactive app controls have AutomationIds' {
        $inspection = Invoke-Ui @('inspect', '--interactive', '--json') -Window $hwnd | ConvertFrom-Json
        function Get-Elements($nodes) {
            foreach ($node in $nodes) {
                if ($null -ne $node) {
                    $node
                    if ($node.PSObject.Properties['children'] -and $node.children) {
                        Get-Elements $node.children
                    }
                }
            }
        }

        $allElements = @(Get-Elements @($inspection.windows | ForEach-Object { $_.elements }))
        if (-not $allElements.Count) {
            throw 'Inspection returned no elements; not an accessibility PASS.'
        }

        $appElements = @($allElements | Where-Object {
            $_.type -match 'Button|TextBox|ComboBox|CheckBox|RadioButton|ToggleSwitch|TabItem|Edit' -and
            $_.name -notmatch 'Minimize|Maximize|Close|System' -and
            $_.className -notmatch 'PickerHost|#32770|CabinetWClass'
        })
        if (-not $appElements.Count) {
            throw 'No app controls were audited; adjust selectors rather than passing.'
        }

        $missingId = @($appElements | Where-Object { -not $_.automationId })
        if ($missingId.Count) {
            throw "Missing AutomationIds: $(($missingId | ForEach-Object { "$($_.type) '$($_.name)'" }) -join ', ')"
        }
    }
}
catch {
    $results.Add([ordered]@{ name = 'Target setup / test execution'; status = 'FAIL'; detail = "$_" })
    Write-Host "[FAIL] Target setup / test execution - $_" -ForegroundColor Red
}
finally {
    try {
        if ($launchedByScript -and -not $KeepRunning -and $Target -eq 'local' -and $AppPid -gt 0) {
            $proc = Get-Process -Id $AppPid -ErrorAction SilentlyContinue
            if ($proc) {
                $proc.CloseMainWindow() | Out-Null
                if (-not $proc.WaitForExit(3000)) {
                    Stop-Process -Id $AppPid -Force -ErrorAction SilentlyContinue
                }
            }
        }
    }
    catch {
        # Best-effort local cleanup
    }

    try {
        if ($uiStarted) {
            Invoke-WinAppChecked (@('ui', 'yield') + $scopeArgs) | Out-Null
        }
    }
    catch {
        $results.Add([ordered]@{ name = 'Release UI workflow'; status = 'FAIL'; detail = "$_" })
    }
    finally {
        $env:WINAPP_UI_WORKFLOW_ID = $previousWorkflowId
    }
}

$failedCount = @($results | Where-Object { $_.status -eq 'FAIL' }).Count
$reportPath = Join-Path $ArtifactDirectory 'test-results.json'
$report = [ordered]@{
    target      = $Target
    appPid      = $AppPid
    workflowId  = $WorkflowId
    passed      = $results.Count - $failedCount
    failed      = $failedCount
    results     = @($results.ToArray())
    screenshots = @($screenshots.ToArray())
}

if (Test-Path -LiteralPath $ArtifactDirectory -PathType Container) {
    $report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $reportPath -Encoding utf8
}

Write-Host "Passed: $($report.passed) | Failed: $failedCount | Results: $reportPath"
if ($failedCount -gt 0) {
    exit 1
}

exit 0
