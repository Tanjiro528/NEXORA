$cpu = $ram = $gpu = $adapter = $null
try {
    $c = Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'" -ErrorAction Stop
    if ($null -ne $c.PercentProcessorTime) { $cpu = [int]$c.PercentProcessorTime }
} catch {}
try {
    $os = Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
    if ($os.TotalVisibleMemorySize -gt 0) { $ram = [math]::Round(100 * (1 - $os.FreePhysicalMemory / $os.TotalVisibleMemorySize)) }
} catch {}
@{ cpu=$cpu; ram=$ram; gpu=$gpu; adapter=$adapter } | ConvertTo-Json -Compress

