$cpu = $ram = $gpu = $adapter = $null
try {
    $c = Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'" -ErrorAction Stop
    if ($null -ne $c.PercentProcessorTime) { $cpu = [int]$c.PercentProcessorTime }
} catch {}
try {
    $os = Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
    if ($os.TotalVisibleMemorySize -gt 0) { $ram = [math]::Round(100 * (1 - $os.FreePhysicalMemory / $os.TotalVisibleMemorySize)) }
} catch {}
try {
    $smi = Join-Path $env:SystemRoot 'System32\nvidia-smi.exe'
    if (![IO.File]::Exists($smi)) { $smi = Join-Path $env:ProgramFiles 'NVIDIA Corporation\NVSMI\nvidia-smi.exe' }
    if ([IO.File]::Exists($smi)) {
        $rows = @(& $smi '--query-gpu=name,utilization.gpu' '--format=csv,noheader,nounits')
        $sample=$rows[0]
        if ($LASTEXITCODE -eq 0 -and $sample -match '^(.+),\s*(\d+)\s*$') { $adapter=$Matches[1]; $gpu=[int]$Matches[2] }
    }
} catch {}
@{ cpu=$cpu; ram=$ram; gpu=$gpu; adapter=$adapter } | ConvertTo-Json -Compress

