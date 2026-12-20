$game=$env:NEXORA_TARGET | ConvertFrom-Json
$key=$game.id
function Plain($html) {
    if (!$html) {return ''}
    $line=[Net.WebUtility]::HtmlDecode([regex]::Replace($html,'<[^>]+>',' '))
    $line=[regex]::Replace($line,'\s+',' ').Trim()
    if ($line.Length -gt 700) {return $line.Substring(0,697)+'...'}
    return $line
}
function StorePage($appid) {
    if ("$appid" -notmatch '^[0-9]{1,10}$') {return}
    $r=Invoke-RestMethod "https://store.steampowered.com/api/appdetails?appids=$appid&l=english" -TimeoutSec 10
    $data=$r.$appid.data
    if ($r.$appid.success -and "$($data.steam_appid)" -eq "$appid" -and $data.type -eq 'game') {return $data}
}
function TitleKey($name) { return ([string]$name).Normalize().ToLowerInvariant().Replace([string][char]174,'').Replace([string][char]8482,'').Replace([char]8217,[char]39).Trim() }
$page=@{description='';image='';minimum=$null;matched=$false}
if ($key -match '^Steam/([0-9]{1,10})$') {
    $d=StorePage $Matches[1]
    if (!$d) {throw 'No matching game'}
} else {
    if ($key -notmatch '^(Epic|GOG|Ubisoft|Rockstar)/') {throw 'Unsupported source'}
    if ($key -match '^GOG/([0-9]{1,12})$') {
        $id=$Matches[1]
        try {
            $g=Invoke-RestMethod "https://api.gog.com/products/${id}?expand=description" -TimeoutSec 10
            if ("$($g.id)" -eq $id) {
                $page.description=Plain $g.description.full
                $page.image=[string]$g.images.background
                if ($page.image.StartsWith('//')) {$page.image='https:'+$page.image}
            }
        } catch {}
    }
    try {
        $name=TitleKey $game.name
        $term=[uri]::EscapeDataString($game.name)
        $search=Invoke-RestMethod "https://store.steampowered.com/api/storesearch/?term=$term&l=english&cc=us" -TimeoutSec 8
        $candidates=@($search.items | Where-Object {(TitleKey $_.name) -eq $name})
        if ($candidates.Count -eq 1) {
            $candidate=StorePage $candidates[0].id
            if ($candidate -and (TitleKey $candidate.name) -eq $name) {$d=$candidate;$page.matched=$true}
        }
    } catch {}
}
if ($d) {
    if (!$page.description) {$page.description=Plain $d.short_description}
    if (!$page.image) {$page.image=$d.header_image}
    $page.minimum=$d.pc_requirements.minimum
}
if (!$page.description -and !$page.image -and !$page.minimum) {throw 'No matched store metadata'}
$page | ConvertTo-Json -Compress
