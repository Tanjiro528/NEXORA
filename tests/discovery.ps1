# Exercises the shipping discovery code without modifying the registry or a real library.
$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ('nexora-test-' + [guid]::NewGuid())
$steam = Join-Path $root 'Steam'
$second = Join-Path $root 'Second library'
$epic = Join-Path $root 'Epic\EpicGamesLauncher\Data\Manifests'
$install = Join-Path $root "Pilot's Choice"
$oldData = $env:ProgramData
try {
    foreach ($dir in "$steam\steamapps", "$second\steamapps\common\Pilot", $epic, $install) {
        [void][IO.Directory]::CreateDirectory($dir)
    }
    $env:ProgramData = $root
    function Get-ItemProperty($Path, $LiteralPath, $ErrorAction) {
        if ($Path -eq 'HKCU:\Software\Valve\Steam') { return @{ SteamPath=$steam } }
        if ($LiteralPath -eq 'mock:gog') { return @{gameID='123';gameName='Pilot GOG';path=$install;exe="$install\Pilot.exe"} }
        if ($LiteralPath -eq 'mock:rockstar') { return @{InstallFolder=$install} }
        if ($LiteralPath -eq 'mock:ubi') { return @{DisplayName='Pilot Connect';InstallLocation=$install} }
    }
    function Get-ChildItem($Path, $LiteralPath, $Filter, [switch]$File, $ErrorAction) {
        if ($LiteralPath) { return Microsoft.PowerShell.Management\Get-ChildItem -LiteralPath $LiteralPath -Filter $Filter -File -ErrorAction SilentlyContinue }
        switch ($Path) {
            'HKLM:\SOFTWARE\GOG.com\Games' { return @{PSPath='mock:gog';PSChildName='123'} }
            'HKLM:\SOFTWARE\Rockstar Games' { return @{PSPath='mock:rockstar';PSChildName='Red Dead Redemption 2'} }
            'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall' { return [PSCustomObject]@{PSPath='mock:ubi';PSChildName='Uplay Install 23'} }
        }
    }
    [IO.File]::WriteAllText("$steam\steamapps\libraryfolders.vdf", ('"path" "' + $second.Replace('\','\\') + '"'))
    [IO.File]::WriteAllText("$second\steamapps\appmanifest_101.acf", ('"appid" "101"', '"name" "Pilot"', '"installdir" "Pilot"' -join [Environment]::NewLine))
    [IO.File]::WriteAllText("$install\Pilot.exe",'')
    [IO.File]::WriteAllText("$install\PlayRDR2.exe",'')
    $item=@{AppName='artifact';DisplayName='Pilot Epic';InstallLocation=$install;LaunchExecutable='Pilot.exe'}
    [IO.File]::WriteAllText("$epic\installed.item",($item | ConvertTo-Json))
    $item.bIsIncompleteInstall=$true
    [IO.File]::WriteAllText("$epic\incomplete.item",($item | ConvertTo-Json))
    [IO.File]::WriteAllText("$epic\broken.item",'{')
    $code=[IO.File]::ReadAllText((Join-Path $PSScriptRoot '..\src-tauri\windows\discover.ps1'))
    $report=(& ([scriptblock]::Create($code))) | ConvertFrom-Json
    foreach ($id in 'Steam/101','Epic/artifact','GOG/123','Rockstar/Red Dead Redemption 2','Ubisoft/23') {
        if (@($report.games | Where-Object id -eq $id).Count -ne 1) { throw "Missing or duplicate fixture: $id" }
    }
    if ($report.games.Count -ne 5 -or $report.warnings.Count -ne 1) { throw 'Unexpected discovery counts' }
    if (($report.games | Where-Object source -eq Epic).target -ne ('com.epicgames.launcher://apps/'+[uri]::EscapeDataString($install)+'?action=launch')) { throw 'Wrong Epic URI' }
    Write-Output 'Passed all five provider fixtures, incomplete install and malformed manifest checks.'
} finally {
    $env:ProgramData=$oldData
    $full=[IO.Path]::GetFullPath($root)
    $tmp=[IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    if ((Split-Path $full -Parent) -eq $tmp -and (Split-Path $full -Leaf) -match '^nexora-test-[0-9a-f-]{36}$') {
        Remove-Item -LiteralPath $full -Recurse -Force
    }
}

