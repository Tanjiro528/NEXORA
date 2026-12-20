$request = $env:NEXORA_TARGET | ConvertFrom-Json
$base = $request.source.TrimEnd('/','\')
$remote = $base -match '^https://'
if (!$remote -and $base -notmatch '^[A-Za-z]:\\') { throw 'Choose a local folder or an HTTPS release URL.' }
$github = $base -match '^https://github\.com/[a-z0-9-]+/[a-z0-9._-]+$'
if ($github) { $base += "/releases/latest/download" }

function Get-ReleaseResponse([Uri]$url) {
    for ($hop=0; $hop -le 4; $hop++) {
        $web = [Net.HttpWebRequest]::Create($url)
        $web.UserAgent = "NEXORA-Update"
        $web.Timeout = 15000
        $web.ReadWriteTimeout = 15000
        $web.AllowAutoRedirect = $false
        $response = $web.GetResponse()
        if ([int]$response.StatusCode -eq 200) { return $response }
        try {
            if (!$github -or [int]$response.StatusCode -notin 301,302,303,307,308) {
                throw "Unexpected release response."
            }
            $next = [Uri]::new($url, $response.Headers["Location"])
            if ($next.Scheme -ne "https" -or !$next.IsDefaultPort -or $next.UserInfo -or
                $next.Host -notin "github.com","release-assets.githubusercontent.com","objects.githubusercontent.com") {
                throw "Unexpected release redirect."
            }
            $url = $next
        } finally { $response.Dispose() }
    }
    throw "Too many release redirects."
}

function Read-ReleaseFile($name, $limit) {
    if (!$remote) {
        $file = Join-Path $base $name
        if ((Get-Item -LiteralPath $file).Length -gt $limit) { throw 'Update file too large.' }
        return ,([IO.File]::ReadAllBytes($file))
    }
    $response = Get-ReleaseResponse "$base/$name"
    try {
        if ([int]$response.StatusCode -ne 200) { throw 'Check the release URL.' }
        $stream = $response.GetResponseStream()
        $buffer = New-Object byte[] 65536
        $data = New-Object IO.MemoryStream
        while (($count = $stream.Read($buffer,0,$buffer.Length)) -gt 0) {
            if ($data.Length + $count -gt $limit) { throw 'Update file too large.' }
            $data.Write($buffer,0,$count)
        }
        return ,$data.ToArray()
    } finally { $response.Dispose() }
}
$manifest = [Text.Encoding]::UTF8.GetString((Read-ReleaseFile 'latest.json' 16384)) | ConvertFrom-Json
$version = [string]$manifest.version
$hash = [string]$manifest.sha256
if ($version -notmatch '^\d+\.\d+\.\d+$' -or $hash -notmatch '^[A-Fa-f0-9]{64}$') { throw 'Invalid update details.' }
$rsa = New-Object Security.Cryptography.RSACryptoServiceProvider
$rsa.PersistKeyInCsp = $false
$rsa.FromXmlString($request.key)
$message = [Text.Encoding]::UTF8.GetBytes("NEXORA|$version|$hash")
if (!$rsa.VerifyData($message,'SHA256',[Convert]::FromBase64String($manifest.signature))) { throw 'Update signature invalid.' }
$newer = [version]$version -gt [version]$request.current
if ($request.install) {
    if (!$newer -or $request.install -ne $version) { throw 'Please check for updates again.' }
    $name = "NEXORA-$version-x64-Setup.exe"
    $payload = Read-ReleaseFile $name 134217728
    $actual = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($payload)).Replace('-','')
    if ($actual -ne $hash) { throw 'Update file did not match its signature.' }
    $directory = [IO.Directory]::CreateDirectory((Join-Path ([IO.Path]::GetTempPath()) ("Nexora-"+[guid]::NewGuid())))
    $path = Join-Path $directory.FullName $name
    [IO.File]::WriteAllBytes($path,$payload)
    Start-Process -FilePath $path -WindowStyle Normal
}
@{version=$version;newer=$newer} | ConvertTo-Json -Compress