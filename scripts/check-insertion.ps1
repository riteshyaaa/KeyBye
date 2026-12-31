$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
$form=New-Object Windows.Forms.Form
$form.Text='Typeless insertion check'
$form.TopMost=$true; $form.StartPosition="CenterScreen"
$form.Width=500
$form.Height=160
$t=New-Object Windows.Forms.TextBox
$t.Width=430
$u=New-Object Windows.Forms.TextBox
$u.Top=45
$plain=$t
$rich=New-Object Windows.Forms.RichTextBox
$rich.SetBounds(0,75,430,40)
$form.Controls.AddRange(@($t,$u,$rich))
$form.Show()
$form.Activate()
$form.Text='Typeless insertion check'
[Windows.Forms.Application]::DoEvents()
if ($env:TYPELESS_TEST_FOCUS -eq '1') {
    Add-Type -ReferencedAssemblies System.Drawing -Name Click -Namespace Typeless -MemberDefinition '[DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(System.Drawing.Point p); [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint x,uint y,uint d,IntPtr e);'
    $old=[Windows.Forms.Cursor]::Position
    $pos=$t.PointToScreen((New-Object Drawing.Point(12,10)))
    if([Typeless.Click]::WindowFromPoint($pos) -eq $t.Handle){
        [Windows.Forms.Cursor]::Position=$pos
        if([Typeless.Click]::WindowFromPoint([Windows.Forms.Cursor]::Position) -eq $t.Handle){
            [Typeless.Click]::mouse_event(2,0,0,0,[IntPtr]::Zero)
            [Typeless.Click]::mouse_event(4,0,0,0,[IntPtr]::Zero)
            Start-Sleep -Milliseconds 150
        }
        [Windows.Forms.Cursor]::Position=$old
        [Windows.Forms.Application]::DoEvents()
    }
}
if (!$form.ContainsFocus) {
    $form.Text='Click this box to start the Typeless insertion check'
    $limit=[Diagnostics.Stopwatch]::StartNew()
    while(!$form.ContainsFocus -and $limit.ElapsedMilliseconds -lt 15000){
        [Windows.Forms.Application]::DoEvents()
        Start-Sleep -Milliseconds 20
    }
    $form.Text='Typeless insertion check'
}
try {
 Add-Type -AssemblyName System.Speech
 $wav = Join-Path ([IO.Path]::GetTempPath()) ("typeless-insertion-" + [guid]::NewGuid() + ".wav")
 $voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
 try {
    $voice.SetOutputToWaveFile($wav)
    $voice.Speak('Please send the meeting notes to my team tomorrow morning.')
 } finally { $voice.Dispose() }
 foreach($mode in 'normal','changed','password','readonly','speech','rich','caret'){
    $t=if($mode -in 'rich','caret'){$rich}else{$plain}
    $t.ReadOnly=($mode -eq 'readonly')
    $t.Clear()
    $u.Clear()
    if($t -eq $plain){$t.UseSystemPasswordChar=($mode -eq 'password')}
    if($t -eq $rich){$t.Text='<>'; $t.SelectionStart=1}
    $null=$t.Focus()
    [Windows.Forms.Application]::DoEvents()
    $p=New-Object Diagnostics.Process
    $p.StartInfo.FileName="$pwd\target\release\examples\check_target.exe"
    $p.StartInfo.Arguments=$form.Handle.ToInt64().ToString()
    if($mode -eq 'speech'){ $p.StartInfo.Arguments += ' "' + $wav + '"' }
    $p.StartInfo.CreateNoWindow=$true
    $p.StartInfo.UseShellExecute=$false
    $p.StartInfo.RedirectStandardError=$true
    $p.StartInfo.RedirectStandardOutput=$true
    $null=$p.Start()
    $time=[Diagnostics.Stopwatch]::StartNew()
    while(!$p.HasExited -and $time.ElapsedMilliseconds -lt 20000){
       [Windows.Forms.Application]::DoEvents()
       if($mode -eq 'caret' -and $time.ElapsedMilliseconds -gt 550){$t.SelectionStart=0}
       if($mode -eq 'changed' -and $time.ElapsedMilliseconds -gt 550){$null=$u.Focus()}
       Start-Sleep -Milliseconds 10
    }
    if(!$p.HasExited){$p.Kill(); throw "Timeout"}
    for($i=0;$i -lt 25;$i++){[Windows.Forms.Application]::DoEvents();Start-Sleep -Milliseconds 8}
    $errorText=$p.StandardError.ReadToEnd()
    if($mode -eq 'speech') {
        if($p.ExitCode -ne 0 -or $t.Text -notmatch 'meeting notes.*tomorrow morning' -or $u.Text){throw "Speech insertion failed. $errorText"}
    }elseif($mode -eq 'caret'){
        if($p.ExitCode -eq 0 -or $t.Text -cne '<>' -or $errorText -notmatch 'Caret moved'){throw "Caret change was missed. $errorText"}
    }elseif($mode -eq 'rich'){
        if($p.ExitCode -ne 0 -or $t.Text -cne '<Typeless हिन्दी मराठी 🧭>' -or $u.Text){throw "Rich text insertion failed. $errorText"}
    }elseif($mode -eq 'normal') {
        if($p.ExitCode -ne 0 -or $t.Text -cne 'Typeless हिन्दी मराठी 🧭' -or $u.Text){throw "Unicode insertion failed. $errorText"}
    }else{
        $reason=if($mode -eq 'password'){'Protected field'}elseif($mode -eq 'readonly'){'Read-only field'}else{'Text field changed'}
        if($p.ExitCode -eq 0 -or $t.Text -or $u.Text -or $errorText -notmatch $reason){throw "Unexpected result for $mode. $errorText"}
    }
    Write-Output "$mode passed"
 }
}finally{
    $form.Close()
    if($wav -and (Test-Path -LiteralPath $wav)){Remove-Item -LiteralPath $wav}
}
