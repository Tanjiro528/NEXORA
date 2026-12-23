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
            $flags=Manifest-Value $body 'StateFlags'
            if ($flags -match '^\d+$' -and ([long]$flags -band 2) -and ([long]$flags -band 4)) { "Steam/$id" }
        }
    }
}

ConvertTo-Json -InputObject @(Find-Steam) -Compress
