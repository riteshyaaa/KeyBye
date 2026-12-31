# Local, synthetic speech only. Run from the workspace root in Windows PowerShell.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$wav = Join-Path ([IO.Path]::GetTempPath()) ("typeless-" + [guid]::NewGuid() + ".wav")
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
try {
    $synth.SetOutputToWaveFile($wav)
    $synth.Speak("Please send the meeting notes to my team tomorrow morning.")
    $synth.SetOutputToNull()
    $result = & .\target\release\typeless.exe wav en $wav
    if ($LASTEXITCODE -ne 0 -or $result -notmatch 'meeting notes.*tomorrow morning') {
        throw "Speech regression. Received '$result'"
    }
    Write-Output $result
} finally {
    $synth.Dispose()
    if (Test-Path -LiteralPath $wav) { Remove-Item -LiteralPath $wav }
}
