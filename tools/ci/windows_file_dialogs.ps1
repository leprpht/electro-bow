# Exercise the editor's two IFileOpenDialog instances on a Windows desktop runner.
# Run with Windows PowerShell, which includes the .NET Framework UI Automation client.
param([Parameter(Mandatory = $true)][string]$Editor)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

function Write-ToneWave([string]$Path) {
    $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew)
    $writer = [IO.BinaryWriter]::new($stream)
    try {
        $frames = 32000
        $ascii = [Text.Encoding]::ASCII
        $writer.Write($ascii.GetBytes('RIFF'))
        $writer.Write([int](36 + 2 * $frames))
        $writer.Write($ascii.GetBytes('WAVEfmt '))
        $writer.Write([int]16)
        $writer.Write([int16]1) # PCM
        $writer.Write([int16]1) # mono
        $writer.Write([int]32000)
        $writer.Write([int]64000)
        $writer.Write([int16]2)
        $writer.Write([int16]16)
        $writer.Write($ascii.GetBytes('data'))
        $writer.Write([int](2 * $frames))
        for ($i = 0; $i -lt $frames; $i++) {
            $writer.Write([int16][Math]::Round(12000 * [Math]::Sin($i * 0.05)))
        }
    } finally { $writer.Dispose() }
}

function Property-Equals($Property, $Value) {
    [System.Windows.Automation.PropertyCondition]::new($Property, $Value)
}

function Select-SlotFile($Process, [string]$Slot, [string]$Path) {
    $element = [System.Windows.Automation.AutomationElement]
    $scope = [System.Windows.Automation.TreeScope]
    $edit = [System.Windows.Automation.ControlType]::Edit
    $button = [System.Windows.Automation.ControlType]::Button
    $children = $scope::Descendants
    $owner = Property-Equals $element::ProcessIdProperty $Process.Id
    $title = "Load Sample $Slot"
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    $diagnostic = 'dialog unavailable'
    while ($deadline.Elapsed.TotalSeconds -lt 65) {
        if ($Process.HasExited) { throw "Editor exited with code $($Process.ExitCode) before selecting $Slot" }
        $windows = $element::RootElement.FindAll($scope::Children, $owner)
        foreach ($dialog in $windows) {
            try {
                if ($dialog.Current.Name -ne $title -or $dialog.Current.ClassName -ne '#32770') { continue }
                # Shell versions expose the file-name edit either inside the standard
                # cmb13 control (1148) or with the accessible label from its sibling.
                $entry = $null
                $combo = $dialog.FindFirst($children, (Property-Equals $element::AutomationIdProperty '1148'))
                if ($null -ne $combo) {
                    if ($combo.Current.ControlType -eq $edit) {
                        $entry = $combo
                    } else {
                        $entry = $combo.FindFirst($children, (Property-Equals $element::ControlTypeProperty $edit))
                    }
                }
                $edits = $dialog.FindAll($children, (Property-Equals $element::ControlTypeProperty $edit))
                if ($null -eq $entry) {
                    $entry = $edits | Where-Object { $_.Current.Name -match '^File name\s*:?' } | Select-Object -First 1
                }
                $buttons = $dialog.FindAll($children, (Property-Equals $element::ControlTypeProperty $button))
                $open = $buttons | Where-Object { $_.Current.AutomationId -eq '1' } | Select-Object -First 1
                if ($null -eq $entry -or $null -eq $open) {
                    $names = $edits | ForEach-Object { "$($_.Current.Name) [$($_.Current.AutomationId)]" }
                    $diagnostic = "file-name entry or Open button unavailable (edits: $($names -join ', '))"
                    continue
                }
                $value = $entry.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
                $value.SetValue($Path)
                if ($value.Current.Value -ne $Path) { throw "File-name field rejected '$Path'" }
                if (-not $open.Current.IsEnabled) { $diagnostic = 'Open button disabled'; continue }
                $open.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
                Write-Host "Selected $Path in the editor's $title dialog"
                return
            } catch [System.Windows.Automation.ElementNotAvailableException] {
                $diagnostic = 'dialog controls changed during UI Automation discovery'
            }
        }
        Start-Sleep -Milliseconds 150
    }
    throw "Timed out waiting for '$title' in editor PID $($Process.Id): $diagnostic"
}

$editorPath = (Resolve-Path -LiteralPath $Editor).Path
$mp3 = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../tests/fixtures/granular-tones-vbr.mp3')).Path
$temp = [IO.Directory]::CreateDirectory((Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())))
$process = $null
try {
    $wav = Join-Path $temp.FullName 'Picker B.wav'
    Write-ToneWave $wav
    $process = Start-Process -FilePath $editorPath -ArgumentList '--file-dialogs' -PassThru -NoNewWindow
    Select-SlotFile $process 'A' $mp3
    Select-SlotFile $process 'B' $wav
    if (-not $process.WaitForExit(70000)) { throw 'Editor timed out during reopen and audio verification' }
    if ($process.ExitCode -ne 0) { throw "Editor smoke test exited with code $($process.ExitCode)" }
} finally {
    if ($null -ne $process) {
        if (-not $process.HasExited) { $process.Kill(); $process.WaitForExit() }
        $process.Dispose()
    }
    Remove-Item -LiteralPath $temp.FullName -Recurse -Force
}
