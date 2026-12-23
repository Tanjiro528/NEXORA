param([Parameter(Mandatory=$true)][string]$Launcher,[Parameter(Mandatory=$true)][string]$OutputFolder)
$ErrorActionPreference='Stop'
$payload=(Resolve-Path -LiteralPath $Launcher).Path
if((Get-Item -LiteralPath $payload).VersionInfo.ProductVersion -ne '1.0.2'){throw 'Expected the NEXORA 1.0.2 Windows release.'}
$out=[IO.Directory]::CreateDirectory($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputFolder)).FullName
$build=Join-Path ([IO.Path]::GetTempPath()) ('NexoraPackage-'+[guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($build)
Copy-Item -LiteralPath $payload -Destination (Join-Path $build 'LauncherExe')
Push-Location $build
try {
& "$env:windir\system32\makecab.exe" /D CompressionType=LZX LauncherExe payload.cab | Out-Null
if($LASTEXITCODE){throw 'Cabinet creation failed'}
$installer=New-Object -ComObject WindowsInstaller.Installer
function Call($obj,$method,$arguments) {
    Write-Host "Method $method"
    $obj.GetType().InvokeMember($method,'InvokeMethod',$null,$obj,$arguments)
}
function Put($obj,$property,$arguments) {
    $obj.GetType().InvokeMember($property,'SetProperty',$null,$obj,$arguments)
}
$msi=Join-Path $build 'NEXORA.msi'
$db=$installer.OpenDatabase([string]$msi,3)
function Table($table,$names,$types,$keys,$rows) {
    $lines=@(($names -join "\t"),($types -join "\t"),((@($table)+$keys) -join "\t"))+$rows
    [IO.File]::WriteAllLines((Join-Path $build "$table.idt"),[string[]]($lines -replace '\\t',([string][char]9)),[Text.Encoding]::ASCII)
    [void]$db.Import([string]$build,"$table.idt")
}
$product='{2C38B703-1341-4886-9769-7524E70BF5E0}'
$upgrade='{A58C0191-5CF1-4D61-9229-BAF3CB389BAF}'
Table 'Property' @('Property','Value') @('s72','l0') @('Property') @(
"ProductCode\t$product","UpgradeCode\t$upgrade",'ProductVersion\t1.0.2','ProductLanguage\t1033','ProductName\tNEXORA','Manufacturer\tNEXORA','SecureCustomProperties\tOLDERPRODUCTS')
Table 'Directory' @('Directory','Directory_Parent','DefaultDir') @('s72','S72','l255') @('Directory') @('TARGETDIR\t\tSourceDir','LocalAppDataFolder\tTARGETDIR\t.','ProgramsDir\tLocalAppDataFolder\tPrograms','INSTALLDIR\tProgramsDir\tNEXORA','ProgramMenuFolder\tTARGETDIR\t.','DesktopFolder\tTARGETDIR\t.')
Table 'Component' @('Component','ComponentId','Directory_','Attributes','Condition','KeyPath') @('s72','S38','s72','i2','S255','S72') @('Component') @('Launcher\t{DB227425-7F21-41ED-B91F-C40D4EA42C71}\tINSTALLDIR\t0\t\tLauncherExe','MenuLink\t{FC12774D-ABD4-4C04-B31D-B12C75E6E7D9}\tProgramMenuFolder\t4\t\tMenuMarker','DesktopLink\t{966EA430-F012-46A6-BB24-00F60790A67C}\tDesktopFolder\t4\t\tDesktopMarker')
Table 'Registry' @('Registry','Root','Key','Name','Value','Component_') @('s72','i2','l255','L255','L0','s72') @('Registry') @('MenuMarker\t1\tSoftware\NEXORA\Installer\tMenuShortcut\t#1\tMenuLink','DesktopMarker\t1\tSoftware\NEXORA\Installer\tDesktopShortcut\t#1\tDesktopLink')
Table 'Feature' @('Feature','Feature_Parent','Title','Description','Display','Level','Directory_','Attributes') @('s38','S38','L64','L255','I2','i2','S72','i2') @('Feature') @('Main\t\tNEXORA\tWindows game launcher\t1\t1\tINSTALLDIR\t0','DesktopIcon\t\tDesktop shortcut\tAdd NEXORA to desktop\t2\t2\t\t0')
Table 'FeatureComponents' @('Feature_','Component_') @('s38','s72') @('Feature_','Component_') @('Main\tLauncher','Main\tMenuLink','DesktopIcon\tDesktopLink')
$fileSize=(Get-Item $payload).Length
Table 'File' @('File','Component_','FileName','FileSize','Version','Language','Attributes','Sequence') @('s72','s72','l255','i4','S72','S20','I2','i4') @('File') @("LauncherExe\tLauncher\tNEXORA.exe\t$fileSize\t1.0.2.0\t\t512\t1")
Table 'Media' @('DiskId','LastSequence','DiskPrompt','Cabinet','VolumeLabel','Source') @('i2','i4','L64','S255','S32','S72') @('DiskId') @('1\t1\t\t#payload.cab\t\t')
Table 'Shortcut' @('Shortcut','Directory_','Name','Component_','Target','Arguments','Description','Hotkey','Icon_','IconIndex','ShowCmd','WkDir') @('s72','s72','l128','s72','s72','S255','L255','I2','S72','I2','I2','S72') @('Shortcut') @('NexoraMenu\tProgramMenuFolder\tNEXORA\tMenuLink\t[#LauncherExe]\t\tNEXORA game launcher\t\t\t\t1\tINSTALLDIR','NexoraDesktop\tDesktopFolder\tNEXORA\tDesktopLink\t[#LauncherExe]\t\tNEXORA game launcher\t\t\t\t1\tINSTALLDIR')
Table 'Upgrade' @('UpgradeCode','VersionMin','VersionMax','Language','Attributes','Remove','ActionProperty') @('s38','S20','S20','S255','i4','S255','s72') @('UpgradeCode','VersionMin','VersionMax','Language','Attributes') @("$upgrade\t0.0.0\t1.0.2\t\t256\t\tOLDERPRODUCTS")
$sequence=@('FindRelatedProducts\t\t25','RemoveExistingProducts\tOLDERPRODUCTS\t1510','CostInitialize\t\t800','FileCost\t\t900','CostFinalize\t\t1000','InstallValidate\t\t1400','InstallInitialize\t\t1500','ProcessComponents\t\t1600','UnpublishFeatures\t\t1800','RemoveRegistryValues\t\t2600','RemoveShortcuts\t\t3200','RemoveFiles\t\t3500','InstallFiles\t\t4000','CreateShortcuts\t\t4500','WriteRegistryValues\t\t5000','RegisterUser\t\t6000','RegisterProduct\t\t6100','PublishFeatures\t\t6300','PublishProduct\t\t6400','InstallFinalize\t\t6600')
Table 'InstallExecuteSequence' @('Action','Condition','Sequence') @('s72','S255','I2') @('Action') $sequence
Table 'AdminExecuteSequence' @('Action','Condition','Sequence') @('s72','S255','I2') @('Action') @('CostInitialize\t\t800','FileCost\t\t900','CostFinalize\t\t1000','InstallValidate\t\t1400','InstallInitialize\t\t1500','InstallAdminPackage\t\t3900','InstallFiles\t\t4000','InstallFinalize\t\t6600')
$si=$db.GetType().InvokeMember('SummaryInformation','GetProperty',$null,$db,@(20))
foreach($item in @(@(1,[int]1252),@(2,'Installation Database'),@(3,'NEXORA Setup 1.0.2'),@(4,'NEXORA'),@(7,'x64;1033'),@(9,('{'+[guid]::NewGuid().ToString().ToUpper()+'}')),@(14,[int]500),@(15,[int]10))) {
    Put $si Property $item
}
[void](Call $si 'Persist' @())
$v=$db.OpenView('INSERT INTO TEMPSTR (Name,Data) VALUES (?,?)'.Replace('TEMPSTR','_Streams'))
$r=$installer.CreateRecord(2)
Put $r StringData @(1,'payload.cab')
[void]$r.SetStream(2,[string](Join-Path $build 'payload.cab'))
[void]$v.Execute($r)
[void](Call $db Commit @())
foreach($object in @($v,$r,$si,$db,$installer)){[void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($object)}
} finally { Pop-Location }

$setup=Join-Path $out 'NEXORA-1.0.2-x64-Setup.exe'
$icon=Join-Path $PSScriptRoot '..\src-tauri\icons\icon.ico'
$source=Join-Path $PSScriptRoot 'Setup.cs'
$msi=Join-Path $build 'NEXORA.msi'
& "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /platform:x64 /optimize+ /reference:System.Windows.Forms.dll /reference:System.Drawing.dll "/win32icon:$icon" "/resource:$msi,NEXORA.msi" "/out:$setup" "$source"
if($LASTEXITCODE){throw 'Setup compilation failed'}
Write-Output "Created $setup"
