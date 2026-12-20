$pc = [ordered]@{cpu=$null;gpu=$null;ram=$null;vram=$null;build=$null;x64=[Environment]::Is64BitOperatingSystem;free=$null;drive=$null}
try { $pc.cpu=(Get-ItemPropertyValue 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0' ProcessorNameString).Trim() } catch {}
try { $pc.build=[int](Get-ItemPropertyValue 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' CurrentBuildNumber) } catch {}
try {
    Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public class InstalledMemory { [DllImport("kernel32.dll")] public static extern bool GetPhysicallyInstalledSystemMemory(out ulong kb); }'
    [uint64]$kb=0
    if ([InstalledMemory]::GetPhysicallyInstalledSystemMemory([ref]$kb)) { $pc.ram=$kb / 1MB }
} catch {}
if ($null -eq $pc.ram) {
    try {
        $modules=Get-CimInstance Win32_PhysicalMemory -ErrorAction Stop
        $bytes=($modules | Measure-Object Capacity -Sum).Sum
        if ($bytes -gt 0) {$pc.ram=$bytes/1GB}
    } catch {}
}
if ($null -eq $pc.ram) {
    try {
        $data=Get-ItemPropertyValue 'HKLM:\SYSTEM\CurrentControlSet\Services\mssmbios\Data' SMBiosData
        $offset=8
        $end=8+[BitConverter]::ToUInt32($data,4)
        $totalMiB=0
        $valid=$end -le $data.Length
        while ($valid -and $offset+4 -le $end) {
            $type=$data[$offset]
            $length=$data[$offset+1]
            if ($type -eq 127) {break}
            if ($length -lt 4 -or $offset+$length -gt $end) {$valid=$false;break}
            if ($type -eq 17 -and $length -ge 14) {
                $size=[BitConverter]::ToUInt16($data,$offset+12)
                if ($size -eq 65535) {$valid=$false;break}
                if ($size -eq 32767) {
                    if ($length -lt 32) {$valid=$false;break}
                    $totalMiB+=([BitConverter]::ToUInt32($data,$offset+28) -band 0x7fffffff)
                } elseif ($size -band 32768) {$totalMiB+=($size -band 32767)/1024}
                else {$totalMiB+=$size}
            }
            $offset+=$length
            while ($offset+1 -lt $end -and ($data[$offset] -ne 0 -or $data[$offset+1] -ne 0)) {$offset++}
            $offset+=2
        }
        if ($valid -and $totalMiB -gt 0) {$pc.ram=$totalMiB/1024}
    } catch {}
}
try {
    $smi=Join-Path $env:SystemRoot 'System32\nvidia-smi.exe'
    $sample=& $smi '--query-gpu=name,memory.total' '--format=csv,noheader,nounits' | Select-Object -First 1
    if ($sample -match '^([^,]+),\s*(\d+)$') { $pc.gpu=$Matches[1].Trim(); $pc.vram=[double]$Matches[2]/1024 }
} catch {}
if (!$pc.gpu) { try { $pc.gpu=(Get-CimInstance Win32_VideoController -ErrorAction Stop | Select-Object -ExpandProperty Name) -join ' / ' } catch {} }
try {
    $d=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($env:NEXORA_TARGET))
    $pc.free=[math]::Floor($d.AvailableFreeSpace/1GB);$pc.drive=$d.Name
} catch {}
$pc | ConvertTo-Json -Compress

