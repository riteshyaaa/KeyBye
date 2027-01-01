# Generate disposable synthetic English fixtures for the local CLI.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$folder = Join-Path ([IO.Path]::GetTempPath()) ("keybye-" + [guid]::NewGuid())
$null = New-Item -ItemType Directory -Path $folder
$manifest = Join-Path $folder 'samples.tsv'
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$sentences = @(
    'Please send the meeting notes to my team tomorrow morning.',
    'Review my changes and write tests for the new login flow.',
    'Could you check the latest version of the project?',
    'Open the folder and save the file on my desktop.'
)
try {
    $synth.SelectVoiceByHints([System.Speech.Synthesis.VoiceGender]::NotSet,
        [System.Speech.Synthesis.VoiceAge]::NotSet, 0, [cultureinfo]'en-US')
    Write-Output $synth.Voice.Name
    for ($i = 0; $i -lt $sentences.Length; $i++) {
        $synth.SetOutputToWaveFile((Join-Path $folder "$i.wav"))
        $synth.Speak($sentences[$i])
        $synth.SetOutputToNull()
        "$i.wav`t$($sentences[$i])" | Add-Content -LiteralPath $manifest -Encoding UTF8
    }
    python scripts/benchmark.py en $manifest
    if ($LASTEXITCODE) { throw 'Speech benchmark failed' }
} finally {
    $synth.Dispose()
    for ($i = 0; $i -lt $sentences.Length; $i++) {
        Remove-Item -LiteralPath (Join-Path $folder "$i.wav") -ErrorAction SilentlyContinue
    }
    Remove-Item -LiteralPath $manifest -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $folder
}
