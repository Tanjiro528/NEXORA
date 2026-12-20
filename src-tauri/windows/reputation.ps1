$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
try {
    $inputData = [Console]::In.ReadToEnd() | ConvertFrom-Json
    if ($inputData.hash -notmatch '^[a-f0-9]{64}$') { throw 'Invalid fingerprint' }
    $url = 'https://www.virustotal.com/api/v3/files/' + $inputData.hash
    $r = Invoke-RestMethod -Uri $url -Headers @{'x-apikey'=$inputData.key} -Method Get -MaximumRedirection 0 -TimeoutSec 20
    $s = $r.data.attributes.last_analysis_stats
    if ($r.data.id -ne $inputData.hash -or $null -eq $s.malicious -or $null -eq $s.suspicious) { throw 'Invalid report' }
    $total = [long]$s.malicious + [long]$s.suspicious + [long]$s.harmless + [long]$s.undetected
    if ($total -eq 0) { 'unknown'; return }
    "$($s.malicious),$($s.suspicious),$total"
} catch {
    switch ([int]$_.Exception.Response.StatusCode) {
        404 { 'unknown' }
        401 { 'key' }
        403 { 'key' }
        429 { 'limit' }
        default { 'offline' }
    }
}

