# List interactive desktop apps and repeat all eligibility checks before a normal close.
$request=$env:NEXORA_TARGET | ConvertFrom-Json
$session=[Diagnostics.Process]::GetCurrentProcess().SessionId
$windows=[IO.Path]::GetFullPath($env:windir).TrimEnd('\')+'\'
function Candidate($process) {
    try {
        $process.Refresh()
        if ($process.SessionId -ne $session -or $process.HasExited -or $process.MainWindowHandle -eq 0) {return}
        $path=$process.MainModule.FileName
        if (!$path -or $path -notmatch '^[a-z]:\\') {return}
        if ($path.StartsWith($windows,[StringComparison]::OrdinalIgnoreCase)) {return}
        if ($request.folder) {
            $folder=[IO.Path]::GetFullPath($request.folder).TrimEnd('\')+'\'
            if ($path.StartsWith($folder,[StringComparison]::OrdinalIgnoreCase)) {return}
        }
        $key=[IO.Path]::GetFileNameWithoutExtension($path).ToLowerInvariant()
        if ($key -ine $process.ProcessName -or ($request.names -and $key -notin $request.names)) {return}
        if ($key -match '^(nexora|explorer|taskmgr|cmd|powershell|pwsh|conhost|windowsterminal|openconsole|applicationframehost|shellexperiencehost|startmenuexperiencehost|searchhost|systemsettings|textinputhost|msedgewebview2|steam|steamwebhelper|galaxyclient|ubisoftconnect|upc|eadesktop|eabackgroundservice|battle.net|rockstarservice|socialclubhelper|gamingservices|xbox.*|riotclient.*|gamebar.*|nvidia.*|amdsoftware|radeonsoftware|presentmon.*|librehardwaremonitor|openhardwaremonitor|msiafterburner|rtss.*|hwinfo.*|codex)$') {return}
        if ($key -match 'launcher|anticheat|installer|setup|unins|updater|security|defender|antivirus|vpn') {return}
        $info=$process.MainModule.FileVersionInfo
        if ("$path $($info.CompanyName) $($info.ProductName)" -match 'anti.?virus|anti.?malware|security|defender|avast|avg technologies|bitdefender|eset|kaspersky|malwarebytes|mcafee|norton|sophos|crowdstrike|sentinelone|trend micro|avira|f-secure|fortinet|anti.?cheat|steamapps|epic games|rockstar games|ubisoft|riot games|gog galaxy|battle\.net|game launcher|windows operating system') {return}
        $token="$($process.Id):$($process.StartTime.ToUniversalTime().Ticks):$($process.MainWindowHandle)"
        return @{key=$key;token=$token;bytes=$process.WorkingSet64}
    } catch {return}
}
if ($request.action -eq "list") {
    $list=@(foreach($p in (Get-Process -ErrorAction SilentlyContinue)) {
        Candidate $p
    })
    ConvertTo-Json -InputObject $list -Compress
    return
}
if ($request.action -ne "close") {throw 'Unknown action.'}
$mine=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$asked=@()
foreach ($item in $request.items) {
    try {
        $number=[int]($item.token.Split(':')[0])
        $p=Get-Process -Id $number -ErrorAction Stop
        $current=Candidate $p
        if (!$current -or $current.token -ne $item.token -or $current.key -ne $item.key) {continue}
        $owner=Get-CimInstance Win32_Process -Filter "ProcessId=$number" -ErrorAction Stop | Invoke-CimMethod -MethodName GetOwnerSid -ErrorAction Stop
        if ($owner.ReturnValue -ne 0 -or $owner.Sid -ne $mine) {continue}
        $current=Candidate $p
        if (!$current -or $current.token -ne $item.token -or $current.key -ne $item.key) {continue}
        if ($p.CloseMainWindow()) {$asked+=$p}
    } catch {continue}
}
$timer=[Diagnostics.Stopwatch]::StartNew()
foreach($p in $asked) {
    try { [void]$p.WaitForExit([int][Math]::Max(0.0,2500.0-$timer.Elapsed.TotalMilliseconds)) } catch {}
}
$exited=0
foreach($p in $asked) {try{if ($p.HasExited){$exited++}}catch{}}
@{asked=$asked.Count;exited=$exited}|ConvertTo-Json -Compress
