$request = $env:NEXORA_TARGET | ConvertFrom-Json
Remove-Item Env:NEXORA_TARGET
$base='https://api.steampowered.com/ISteamUser'
function Steam($endpoint) {
  Invoke-RestMethod -Uri "$base/$endpoint" -Headers @{"x-webapi-key"=$request.key} -TimeoutSec 12 -MaximumRedirection 0 -ErrorAction Stop
}
$data=Steam "GetFriendList/v1/?steamid=$($request.account)&relationship=friend"
if (!$data.friendslist) {throw 'Unavailable'}
$ids=@($data.friendslist.friends | ForEach-Object {$_.steamid} | Where-Object {$_ -match '^\d{17}$'})
$players=@(for($i=0;$i -lt $ids.Count;$i+=100) {
  $batch=$ids[$i..([math]::Min($i+99,$ids.Count-1))] -join ','
  $res=Steam "GetPlayerSummaries/v2/?steamids=$batch"
  foreach($p in $res.response.players) {
    @{name=[string]$p.personaname;state=[int]$p.personastate;game=[string]$p.gameextrainfo}
  }
})
ConvertTo-Json -InputObject $players -Compress
