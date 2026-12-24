# Only report processes belonging to the requested game.
$g=$env:NEXORA_TARGET | ConvertFrom-Json
$prefix=[IO.Path]::GetFullPath($g.folder).TrimEnd('\')+'\'
$matchGame=Get-Process -ErrorAction SilentlyContinue | Where-Object {
    try {
        $p=$_.Path
        if (!$p) {return $false}
        if ($null -ne $g.batchPids) {
            if ($g.pinned) {
                return "$($_.Id)/$($_.StartTime.ToUniversalTime().Ticks)" -eq $g.pinned
            }
            return ($g.batchPids -contains $_.Id) -and $_.MainWindowHandle -ne 0 -and
                ([DateTimeOffset]$_.StartTime).ToUnixTimeMilliseconds() -ge [long]$g.startedMs -and
                $_.ProcessName -notmatch '^(cmd|conhost|OpenConsole|WindowsTerminal|powershell|pwsh|explorer|steam|steamwebhelper|EpicGamesLauncher)$|crash(report|pad|handler)|unins\d*|setup|updater|redist|easyanticheat|launcher$'
        }
        if ($g.exact) {
            if ($p -ine $g.target) {return $false}
            if ($null -ne $g.startedMs) {
                return ([DateTimeOffset]$_.StartTime).ToUnixTimeMilliseconds() -ge [long]$g.startedMs
            }
            return $true
        }
        $_.MainWindowHandle -ne 0 -and $p.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase) -and
            $_.ProcessName -notmatch '(?i)crash(report|pad|handler)|unins\d*|setup|updater|redist|easyanticheat|launcher$'
    } catch { $false }
} | Select-Object -First 1
if (!$matchGame) {'null';return}
$token="$($matchGame.Id)/$($matchGame.StartTime.ToUniversalTime().Ticks)"
if ($g.quiet) {@{token=$token;metrics=@{}} | ConvertTo-Json -Compress;return}
$metrics=@{}
function Number($value) {
    [double]$n=0
    if ($null -ne $value -and [double]::TryParse([string]$value,[Globalization.NumberStyles]::Float,[Globalization.CultureInfo]::InvariantCulture,[ref]$n) -and $n -ge 0 -and ![double]::IsInfinity($n)) {return $n}
}
try {
    $cpu=Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'" -ErrorAction Stop
    $metrics.cpu=Number $cpu.PercentProcessorTime
} catch {}
try {
    $os=Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
    if($os.TotalVisibleMemorySize -gt 0){$metrics.ram=100*(1-$os.FreePhysicalMemory/$os.TotalVisibleMemorySize)}
} catch {}
try {
    $smi=Join-Path $env:SystemRoot 'System32\nvidia-smi.exe'
    if (![IO.File]::Exists($smi)) { $smi = Join-Path $env:ProgramFiles 'NVIDIA Corporation\NVSMI\nvidia-smi.exe' }
    $rows=@(& $smi '--query-gpu=utilization.gpu,temperature.gpu,power.draw,memory.used,memory.total' '--format=csv,noheader,nounits')
    $csv=$rows[0]
    if ($LASTEXITCODE -eq 0 -and $csv) {
        $v=$csv -split ',\s*'
        $metrics.gpu=Number $v[0];$metrics.gpuTemp=Number $v[1];$metrics.gpuPower=Number $v[2]
        $used=Number $v[3];$total=Number $v[4]
        if ($total -gt 0 -and $null -ne $used) {$metrics.vram=100*$used/$total}
    }
} catch {}
foreach($provider in "root\LibreHardwareMonitor","root\OpenHardwareMonitor") {
try {
    $sensors=Get-CimInstance -Namespace $provider -ClassName Sensor -ErrorAction Stop
    foreach($s in $sensors){
        if($s.Identifier -match '^/(intelcpu|amdcpu)/\d+/') {
            if($s.SensorType -eq 'Temperature' -and $s.Name -in 'CPU Package','Core (Tctl/Tdie)','CPU (Tctl/Tdie)','CPU Tdie','Tdie','Core Average') {
                $temp=Number $s.Value
                if($temp -gt 0 -and $temp -lt 150 -and (!$metrics.cpuTemp -or $s.Name -ne 'Core Average')) {$metrics.cpuTemp=$temp}
            }
            if($s.SensorType -eq 'Power' -and $s.Name -in 'CPU Package','Package') {$metrics.cpuPower=Number $s.Value}
        }
        if($s.Identifier -match '^/ram/\d+/' -and $s.Name -eq 'Memory' -and $s.SensorType -eq 'Load') {$metrics.ram=Number $s.Value}
        if($s.Identifier -match '^/ram/0/' -and $s.SensorType -eq 'Temperature' -and $s.Name -in 'Memory','DIMM #1') {$metrics.ramTemp=Number $s.Value}
        if($s.Identifier -match '^/ram/0/' -and $s.SensorType -eq 'Power' -and $s.Name -in 'Memory','DIMM #1') {$metrics.ramPower=Number $s.Value}
    }
} catch {}
if($metrics.cpuTemp){break}
}
try {
    $volume=[IO.Path]::GetPathRoot($g.folder).TrimEnd('\')
    if ($volume -match '^[A-Z]:$') {
        $drive=Get-CimInstance Win32_PerfFormattedData_PerfDisk_LogicalDisk -Filter "Name='$volume'" -ErrorAction Stop
        if ($null -ne $drive.PercentIdleTime -and $drive.PercentIdleTime -le 100) {$metrics.driveLoad=100-$drive.PercentIdleTime}
        $disk=Get-Partition -DriveLetter $volume[0] -ErrorAction Stop | Get-Disk -ErrorAction Stop
        if ($disk.SerialNumber) {
            $physical=@(Get-PhysicalDisk -ErrorAction Stop | Where-Object {$_.SerialNumber -and $_.SerialNumber.Trim() -eq $disk.SerialNumber.Trim()})
            if ($physical.Count -eq 1) {
                $health=$physical[0] | Get-StorageReliabilityCounter -ErrorAction Stop
                if ($health.Temperature -gt 0) {$metrics.driveTemp=Number $health.Temperature}
            }
        }
    }
} catch {}
@{token=$token;metrics=$metrics} | ConvertTo-Json -Compress

