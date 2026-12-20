param([Parameter(Mandatory=$true)][string]$Setup,[Parameter(Mandatory=$true)][string]$PrivateKey)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Security
$installer=Get-Item -LiteralPath $Setup
if ($installer.Name -notmatch '^NEXORA-(\d+\.\d+\.\d+)-x64-Setup\.exe$') { throw 'Unexpected installer name.' }
$version=$Matches[1]
$hash=(Get-FileHash -LiteralPath $installer.FullName -Algorithm SHA256).Hash
$protected=[IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $PrivateKey).Path)
$key=[Security.Cryptography.ProtectedData]::Unprotect($protected,$null,'CurrentUser')
$rsa=New-Object Security.Cryptography.RSACryptoServiceProvider
$rsa.PersistKeyInCsp=$false
$rsa.FromXmlString([Text.Encoding]::UTF8.GetString($key))
if ($rsa.ToXmlString($false) -ne (Get-Content -Raw (Join-Path $PSScriptRoot '..\src-tauri\windows\release.xml')).Trim()) { throw 'Wrong release key.' }
$message=[Text.Encoding]::UTF8.GetBytes("NEXORA|$version|$hash")
$signature=[Convert]::ToBase64String($rsa.SignData($message,'SHA256'))
$json=@{version=$version;sha256=$hash;signature=$signature}|ConvertTo-Json
[IO.File]::WriteAllText((Join-Path $installer.DirectoryName 'latest.json'),$json)