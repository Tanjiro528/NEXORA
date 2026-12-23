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
    $pending=Join-Path $PSScriptRoot '..\src-tauri\windows\pending.ps1'
    if ((& $pending) -ne '[]') {throw 'Unexpected pending update'}
    [IO.File]::AppendAllText("$second\steamapps\appmanifest_101.acf", [Environment]::NewLine+'"StateFlags" "6"')
    if ((& $pending) -ne '["Steam/101"]') {throw 'Installed game requiring update was missed'}
    function Invoke-RestMethod($Uri,$Headers,$TimeoutSec,$MaximumRedirection,$ErrorAction) {
        if ($Headers['x-webapi-key'] -ne ('0'*32) -or $Uri.Contains('key=') -or $MaximumRedirection -ne 0) { throw 'Unexpected authentication or redirect' }
        if ($Uri -match 'GetFriendList') {return @{friendslist=@{friends=@(@{steamid='76561198000000000'})}}}
        if ($Uri -match 'GetPlayerSummaries') {return @{response=@{players=@(@{personaname='Test';personastate=1;gameextrainfo='Pilot'})}}}
        throw 'Unexpected endpoint'
    }
    $prior=$env:NEXORA_TARGET
    try {
        $env:NEXORA_TARGET=@{key=('0'*32);account='76561198000000001'}|ConvertTo-Json -Compress
        $friends=(& (Join-Path $PSScriptRoot '..\src-tauri\windows\friends.ps1')) | ConvertFrom-Json
        if ($friends.name -ne 'Test' -or $friends.game -ne 'Pilot') {throw 'Unexpected friend list'}
    } finally { $env:NEXORA_TARGET=$prior }
    Write-Output 'Steam update and friends fixtures passed.'
    Write-Output 'Passed all five provider fixtures, incomplete install and malformed manifest checks.'
} finally {
    $env:ProgramData=$oldData
    $full=[IO.Path]::GetFullPath($root)
    $tmp=[IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    if ((Split-Path $full -Parent) -eq $tmp -and (Split-Path $full -Leaf) -match '^nexora-test-[0-9a-f-]{36}$') {
        Remove-Item -LiteralPath $full -Recurse -Force
    }
}

