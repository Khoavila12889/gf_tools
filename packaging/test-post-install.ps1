$ErrorActionPreference='Stop'
$worker=Join-Path (Split-Path $PSScriptRoot -Parent) 'rust\qsu_common\src\post_install.ps1'
$tokens=$null;$errors=$null
[System.Management.Automation.Language.Parser]::ParseFile($worker,[ref]$tokens,[ref]$errors) | Out-Null
if($errors.Count){throw ($errors | Out-String)}
. $worker -LibraryOnly
function Assert($condition,$message){if(!$condition){throw $message}}
$apps=@(Get-AppCatalogue)
foreach($fixture in @(@{Index=0;Name='qsu-ultraviewer.exe'},@{Index=2;Name='qsu-7z2606-x64.exe'})) {
    $download=Join-Path $env:TEMP $fixture.Name
    if(Test-Path -LiteralPath $download){Assert-Installer $apps[$fixture.Index] $download; Write-Output "Verified official installer: $($apps[$fixture.Index].Id)"}
}
Assert ($apps.Count -eq 7) 'Expected six automatic apps and UniKey'
Assert ($apps[0].Id -eq 'UltraViewer') 'Remote support must be attempted first'
$fake=Join-Path $env:TEMP ('qsu-invalid-installer-'+[Guid]::NewGuid()+'.exe')
Set-Content -LiteralPath $fake -Value 'not an installer'
try {
    foreach($app in $apps) {
        $rejected=$false
        try {Assert-Installer $app $fake}catch{$rejected=$true}
        Assert $rejected "Invalid installer accepted for $($app.Id)"
    }
} finally {Remove-Item -LiteralPath $fake -Force}
# No installation or download occurs in these tests.
function Write-SetupLog($Message){}
$script:attempted=@()
function Install-App($App){$script:attempted+=$App.Id;if($App.Id -eq 'UltraViewer'){throw 'simulated offline failure'}}
function Install-ManualApp($App){$script:manual=$App.Id}
$result=@(Install-AppBatch)
Assert ($script:manual -eq 'UniKey' -and $result[6].status -eq 'manual') 'UniKey must remain manual'
Assert (($script:attempted -join ',') -eq 'UltraViewer,Chrome,7-Zip,Notepad++,VLC,SumatraPDF') 'One app failure prevented later attempts'
Assert ($result[0].status -eq 'failed') 'False success for failed install'
Assert ($result[1].status -eq 'installed' -and $result[2].status -eq 'installed') 'Independent app results lost'
. $worker -LibraryOnly
function Find-InstalledApp($App){return 'C:\Program Files\test.exe'}
function Write-SetupLog($Message){}
function Invoke-WebRequest {throw 'Download should not run for an installed app'}
function Invoke-Installer {throw 'Installer should not run for an installed app'}
Install-App $apps[0]
Write-Output 'PASS: parser, reject corrupt installers, isolate app failures, skip installed applications. No software installed.'

# Mock all operations that touch the OS, including network, registry and setup.
& {
    $script:events=@()
    function Test-Path {return $true}
    function Get-ItemProperty {return $script:policy}
    function New-ItemProperty {param($LiteralPath,$Name,$Value,$PropertyType) $script:events+="$Name=$Value"}
    function Restore-StagedWifiProfiles($Folder='WifiProfiles'){$script:events+=$Folder}
    function Install-PeTailscale {$script:events+='Tailscale'}
    $script:policy=@{}
    $NotifyUpdates=$InstallTailscale=$PeWifi=$true
    Invoke-DesktopOptions
    Assert (($script:events -join ',') -eq 'AUOptions=2,PeWifi,Tailscale') 'Wrong desktop order'
    $script:policy=@{AUOptions=4}
    $script:events=@()
    Invoke-DesktopOptions
    Assert (($script:events -join ',') -eq 'PeWifi,Tailscale') 'Existing policy overwritten'
    $NotifyUpdates=$InstallTailscale=$PeWifi=$false
    $script:events=@()
    Invoke-DesktopOptions
    Assert (($script:events -join ',') -eq 'WifiProfiles') 'Legacy wizard changed'
}
Write-Output 'PASS: first logon options, existing policy and legacy defaults.'

& {
    $script:Root=Join-Path $env:TEMP ([Guid]::NewGuid().ToString())
    $script:imports=0
    function Test-Path {param($LiteralPath,$PathType) return $PathType -eq 'Container'}
    function Start-Service {}
    function Start-Sleep {}
    function Get-ChildItem {return @(@{FullName='one.xml'},@{FullName='two.xml'})}
    function Set-Content {}
    function Remove-Item {}
    function netsh.exe {
        $script:imports++
        $script:LASTEXITCODE=if($script:imports -eq 1){1}else{0}
    }
    Restore-StagedWifiProfiles 'PeWifi'
    Assert ($script:imports -eq 3) 'Only failed WLAN profiles should be retried'
}
Write-Output 'PASS: simulated delayed WLAN adapter.'
