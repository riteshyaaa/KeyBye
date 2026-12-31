# Run from a dedicated desktop session. The test never sends Enter.
param([string] $ChildId)
$ErrorActionPreference = 'Stop'
if (!$ChildId) {
    $id = [guid]::NewGuid().ToString('N')
    $result = Join-Path ([IO.Path]::GetTempPath()) "typeless-$id.txt"
    wt.exe -w new new-tab --title "Typeless insertion check" --suppressApplicationTitle powershell.exe -NoProfile -File "$PSCommandPath" -ChildId $id
    try {
        for ($i=0; $i -lt 150; $i++) {
            Start-Sleep -Milliseconds 100
            if (Test-Path -LiteralPath $result) {
                $status = Get-Content -LiteralPath $result -Raw
                if ($status -ne 'passed') { throw $status }
                Write-Output 'Windows Terminal received the exact Unicode phrase without Enter.'
                return
            }
        }
        throw 'Timed out waiting for Windows Terminal'
    } finally {
        if (Test-Path -LiteralPath $result) { Remove-Item -LiteralPath $result }
    }
    return
}

if ($ChildId -notmatch '^[a-f0-9]{32}$') { throw 'Invalid test ID' }
$result = Join-Path ([IO.Path]::GetTempPath()) "typeless-$ChildId.txt"
$escape = [char]27
try {
    Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
    Add-Type -Name Terminal -Namespace Check -MemberDefinition '[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();'
    [Console]::Write("$escape[?1049h")
    Write-Host 'Disposable Typeless terminal. Leave this prompt focused.'
    [Console]::Write('> ')
    Start-Sleep -Milliseconds 1400
    $element = [Windows.Automation.AutomationElement]::FocusedElement
    $handle = [Check.Terminal]::GetForegroundWindow()
    $window = [Windows.Automation.AutomationElement]::FromHandle($handle)
    if ($window.Current.Name -ne 'Typeless insertion check' -or $element.Current.ClassName -ne 'TermControl') {
        throw 'Expected a focused test terminal'
    }
    $process = New-Object Diagnostics.Process
    $process.StartInfo.FileName = (Resolve-Path "$PSScriptRoot\..\target\release\examples\check_target.exe").Path
    $process.StartInfo.Arguments = "$($handle.ToInt64()) --terminal"
    $process.StartInfo.UseShellExecute = $false
    $process.StartInfo.RedirectStandardOutput = $true
    $process.StartInfo.RedirectStandardError = $true
    $process.StartInfo.CreateNoWindow = $true
    $null = $process.Start()
    if (!$process.WaitForExit(7000)) { $process.Kill(); throw 'Target check timed out' }
    if ($process.ExitCode) { throw $process.StandardError.ReadToEnd() }
    Start-Sleep -Milliseconds 500
    $got = ''
    while ([Console]::KeyAvailable) { $got += [Console]::ReadKey($true).KeyChar }
    $expected = 'Typeless '+[string]::Concat([char[]](0x939,0x93f,0x928,0x94d,0x926,0x940,32,0x92e,0x930,0x93e,0x920,0x940,32,0xd83e,0xdded))
    if (!$got.Equals($expected)) { throw 'Unexpected input in test terminal' }
    $status = 'passed'
} catch {
    $status = $_.Exception.Message
} finally {
    [Console]::Write("$escape[?1049l")
    [IO.File]::WriteAllText($result,$status)
}
exit 0
