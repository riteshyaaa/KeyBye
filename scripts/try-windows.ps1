# An isolated editor for exercising the real global shortcut. No microphone
# access, keyboard simulation, clipboard operations or transcript logging.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()

$exe = (Resolve-Path (Join-Path $PSScriptRoot '..\target\release\typeless-desktop.exe')).Path
$app = Get-Process -Name typeless-desktop -ErrorAction SilentlyContinue |
    Where-Object Path -eq $exe | Select-Object -First 1
if (!$app) {
    $app = Start-Process -FilePath $exe -WorkingDirectory (Split-Path -Parent $exe) -PassThru
    $null = $app.WaitForInputIdle(10000)
}

$settings = Join-Path $env:LOCALAPPDATA 'org.typeless.dictation\settings.json'
$saved = if (Test-Path -LiteralPath $settings) {
    Get-Content -LiteralPath $settings -Raw -Encoding UTF8 | ConvertFrom-Json
}

$form = New-Object Windows.Forms.Form
$form.Text = 'Typeless | Dictation test'
$form.StartPosition = 'CenterScreen'
$form.Font = [Drawing.Font]::new('Segoe UI', 11)
$form.ClientSize = [Drawing.Size]::new(620, 366)
$form.MinimumSize = $form.Size
$form.BackColor = [Drawing.ColorTranslator]::FromHtml('#f7faf6')
$form.ForeColor = [Drawing.ColorTranslator]::FromHtml('#163a31')

$title = New-Object Windows.Forms.Label
$title.Text = 'Try voice typing'
$title.Font = [Drawing.Font]::new('Segoe UI', 17, [Drawing.FontStyle]::Bold)
$title.SetBounds(24, 15, 565, 39)

$guide = New-Object Windows.Forms.Label
$guide.SetBounds(26, 62, 570, 64)
$guide.Text = if (!$saved.enabled) {
    'Enable the global shortcut in Typeless. Click in the box and use your shortcut to dictate.'
} elseif ($saved.hold) {
    "Click in the box and hold $($saved.shortcut). Wait for Listening, speak, then release the keys."
} else {
    "Click in the box and press $($saved.shortcut). Wait for Listening, speak, then press $($saved.shortcut) again."
}

$editor = New-Object Windows.Forms.TextBox
$editor.AccessibleName = 'Dictation test editor'
$editor.Multiline = $true
$editor.ScrollBars = 'Vertical'
$editor.Font = [Drawing.Font]::new('Segoe UI', 13)
$editor.SetBounds(26, 130, 568, 155)
$editor.Anchor = 'Top, Bottom, Left, Right'
$editor.TabIndex = 0

$note = New-Object Windows.Forms.Label
$note.SetBounds(26, 311, 450, 40)
$note.Anchor = 'Bottom, Left'
$note.Text = 'Closing this editor discards the text.'

$clear = New-Object Windows.Forms.Button
$clear.Text = 'Clear'
$clear.SetBounds(494, 302, 100, 40)
$clear.Anchor = 'Bottom, Right'
$clear.Add_Click({ $editor.Clear(); $null = $editor.Focus() })
$form.Controls.AddRange(@($title, $guide, $editor, $note, $clear))
$form.Add_Shown({ $form.Activate(); $null = $editor.Focus() })
try { [Windows.Forms.Application]::Run($form) } finally { $form.Dispose() }
