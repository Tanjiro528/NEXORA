# Desktop integration test. Only the two test processes created here can receive a close request.
$ErrorActionPreference='Stop'
$directory=Join-Path ([IO.Path]::GetTempPath()) ('nexora-cleanup-'+[guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($directory)
$previous=$env:NEXORA_TARGET
$program=Join-Path $directory 'Fixture.cs'
$tool=Join-Path $directory 'NexoraCleanupTest.exe'
$script=Join-Path $PSScriptRoot '..\src-tauri\windows\cleanup.ps1'
@'
using System;
using System.Windows.Forms;
class Fixture : Form {
    [STAThread] static void Main(string[] args) {
        var f = new Fixture();
        f.Text = "NEXORA cleanup test";
        f.ShowInTaskbar = true;
        f.Opacity = 0;
        f.StartPosition=FormStartPosition.Manual; f.Left=-3000;
        bool refuse = args.Length>0;
        var timer = new Timer { Interval=20000 };
        timer.Tick += (s,e)=>{refuse=false; f.Close(); Application.ExitThread();};
        f.FormClosing += (s,e)=>{if(refuse)e.Cancel=true;};
        timer.Start();
        Application.Run(f);
    }
    protected override bool ShowWithoutActivation {get{return true;}}

}
'@ | Set-Content $program
function Check-Window($payload){
    $env:NEXORA_TARGET=$payload|ConvertTo-Json -Depth 5 -Compress
    $code=Get-Content -Raw $script
    $response=& powershell.exe -NoLogo -NonInteractive -NoProfile -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code))) 2>$null
    if ($LASTEXITCODE) {throw 'Windows helper failed'}
    $response|ConvertFrom-Json
}
try {
    & "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /reference:System.Windows.Forms.dll /reference:System.Drawing.dll "/out:$tool" $program
    if ($LASTEXITCODE){throw 'Test app compilation failed'}
    $ok=Start-Process -FilePath $tool -PassThru -WindowStyle Hidden
    $refuse=Start-Process -FilePath $tool -ArgumentList 'refuse' -PassThru -WindowStyle Hidden
    [void]$ok.WaitForInputIdle(3000)
    [void]$refuse.WaitForInputIdle(3000)
    $ok.Refresh();$refuse.Refresh()
    Write-Output "Test window handles: $($ok.MainWindowHandle), $($refuse.MainWindowHandle)"
    $names=@('nexoracleanuptest')
    $items=@(Check-Window @{action='list';names=$names}|Where-Object {($_.token.Split(':')[0] -as [int]) -in @($ok.Id,$refuse.Id)})
    if($items.Count -ne 2){throw "Expected two test windows, got $($items.Count)"}
    $invalid=@{token=($items[0].token -replace ':\d+$',':0');key=$items[0].key}
    $a=Check-Window @{action='close';names=$names;items=@($invalid)}
    if($a.asked -ne 0){throw 'Stale window was targeted'}
    $b=Check-Window @{action='close';names=$names;items=$items}
    if($b.asked -ne 2 -or $b.exited -ne 1 -or !$ok.HasExited -or $refuse.HasExited){throw "Unexpected result $($b|ConvertTo-Json)"}
    'PASS — stale window skipped, one normal close, second app allowed to refuse.'
} finally {
    $env:NEXORA_TARGET=$previous
    foreach($p in @($ok,$refuse)){if($p){[void]$p.WaitForExit(22000)}}
    if((Split-Path $directory -Leaf) -match '^nexora-cleanup-[0-9a-f-]{36}$'){
        foreach($path in @($program,$tool)){if(Test-Path -LiteralPath $path){Remove-Item -LiteralPath $path}}
        [IO.Directory]::Delete($directory)
    }
}
