$ErrorActionPreference = 'Stop'
$games = [Collections.Generic.List[object]]::new()
$warnings = [Collections.Generic.List[string]]::new()

function Add-Game($source, $key, $name, $folder, $target, $executable=$null) {
    if ($name -and $key -and $target -and $folder -and [IO.Directory]::Exists($folder)) {
        $games.Add(@{ id="$source/$key"; name=$name; source=$source; folder=$folder; target=$target; executable=$executable })
    }
}
function Manifest-Value($body, $field) {
    [regex]::Match($body, '(?im)^\s*"' + $field + '"\s+"([^"\r\n]+)"').Groups[1].Value
}
function Find-Steam {
    $homePath = (Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction SilentlyContinue).SteamPath
    if (!$homePath) { $homePath = Join-Path ${env:ProgramFiles(x86)} 'Steam' }
    $libraries = @($homePath)
    $index = Join-Path $homePath 'steamapps\libraryfolders.vdf'
    if ([IO.File]::Exists($index)) {
        foreach ($match in [regex]::Matches([IO.File]::ReadAllText($index), '(?im)^\s*"path"\s+"([^"]+)"')) {
            $libraries += $match.Groups[1].Value.Replace('\\','\')
        }
    }
    foreach ($library in ($libraries | Select-Object -Unique)) {
        $apps = Join-Path $library 'steamapps'
        foreach ($file in (Get-ChildItem -LiteralPath $apps -Filter 'appmanifest_*.acf' -File -ErrorAction SilentlyContinue)) {
            $body = [IO.File]::ReadAllText($file.FullName)
            $id = Manifest-Value $body 'appid'
            $dir = Manifest-Value $body 'installdir'
            if ($id -notmatch '^\d+$' -or $id -eq '228980' -or !$dir -or ($dir -match '[\\/:]' -or $dir -in '.', '..')) { continue }
            Add-Game Steam $id (Manifest-Value $body 'name') (Join-Path $apps "common\$dir") "steam://rungameid/$id"
        }
    }
}
function Find-Epic {
    $path = Join-Path $env:ProgramData 'Epic\EpicGamesLauncher\Data\Manifests'
    foreach ($file in (Get-ChildItem -LiteralPath $path -Filter '*.item' -File -ErrorAction SilentlyContinue)) {
        try {
            $m = [IO.File]::ReadAllText($file.FullName) | ConvertFrom-Json
            if ($m.bIsIncompleteInstall -or !$m.LaunchExecutable -or !$m.InstallLocation -or ![IO.File]::Exists((Join-Path $m.InstallLocation $m.LaunchExecutable))) { continue }
            $uri = 'com.epicgames.launcher://apps/' + [uri]::EscapeDataString($m.InstallLocation) + '?action=launch'
            Add-Game Epic $m.AppName $m.DisplayName $m.InstallLocation $uri (Join-Path $m.InstallLocation $m.LaunchExecutable)
        } catch { $warnings.Add("Skipped unreadable Epic manifest $($file.Name)") }
    }
}
function Find-RegistryGames {
    foreach ($base in 'HKLM:\SOFTWARE', 'HKLM:\SOFTWARE\WOW6432Node') {
        foreach ($k in (Get-ChildItem "$base\Microsoft\Windows\CurrentVersion\Uninstall" -ErrorAction SilentlyContinue | Where-Object PSChildName -match '^Uplay Install \d+$')) {
            $u = Get-ItemProperty -LiteralPath $k.PSPath
            $id = $k.PSChildName.Substring(14)
            Add-Game Ubisoft $id $u.DisplayName $u.InstallLocation "uplay://launch/$id/0"
        }
        foreach ($k in (Get-ChildItem "$base\GOG.com\Games" -ErrorAction SilentlyContinue)) {
            $g = Get-ItemProperty -LiteralPath $k.PSPath
            if ($g.gameID -match '^\d+$' -and $g.exe -and [IO.File]::Exists($g.exe) -and [IO.Path]::GetExtension($g.exe) -ieq '.exe') {
                Add-Game GOG $g.gameID $g.gameName $g.path $g.exe
            }
        }
        foreach ($k in (Get-ChildItem "$base\Rockstar Games" -ErrorAction SilentlyContinue)) {
            $g = Get-ItemProperty -LiteralPath $k.PSPath
            $folder = $g.InstallFolder
            if (!$folder) { $folder = $g.InstallFolderSteam }
            if (!$folder) { continue }
            foreach ($entry in @('PlayGTAV.exe','PlayRDR2.exe','PlayGTAIV.exe','PlayMaxPayne3.exe','PlayL.A.Noire.exe')) {
                $exe = Join-Path $folder $entry
                if ([IO.File]::Exists($exe)) { Add-Game Rockstar $k.PSChildName $k.PSChildName $folder $exe; break }
            }
        }
    }
}
foreach ($provider in 'Find-Steam','Find-Epic','Find-RegistryGames') {
    try { & $provider } catch { $warnings.Add("$provider failed. $($_.Exception.Message)") }
}
@{ games=$games.ToArray(); warnings=$warnings.ToArray() } | ConvertTo-Json -Depth 4 -Compress

