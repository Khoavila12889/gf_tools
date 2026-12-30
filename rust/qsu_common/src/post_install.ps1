param([switch]$LibraryOnly,[switch]$NotifyUpdates,[switch]$InstallTailscale,[switch]$PeWifi)
$ErrorActionPreference = 'Stop'
if(Test-Path -LiteralPath (Join-Path $PSScriptRoot 'Telegram.ps1')){. (Join-Path $PSScriptRoot 'Telegram.ps1')}
# The source checkout uses a lowercase filename; staged Windows files use PascalCase.
elseif(Test-Path -LiteralPath (Join-Path $PSScriptRoot 'telegram.ps1')){. (Join-Path $PSScriptRoot 'telegram.ps1')}

function Get-AppCatalogue {
    # v0.7.32: mo rong danh muc ung dung co ban. Moi ban tai deu ghim
    # SHA256 cua dung file chinh hang (da kiem chung khi dong goi) —
    # Assert-Installer doi chieu hash truoc khi chay. Ung dung khong
    # co ban cai silent thi danh dau Manual=$true: script chi tai ve +
    # giai nen vao ProgramData\QSU\Manual\<Id> de nguoi dung cai tay.
    # v0.7.34: sua 2 hash ghim bi loi go thieu/sai 1 ky tu (VLC, UniKey)
    # — ca thuc dia 03/12/2026 tai dung file chinh hang nhung bi chan o
    # buoc doi chieu SHA256. Moi Hash phai du 64 ky tu hex (co unit test
    # trong post_install.rs canh giu).
    # v0.7.43: file dem cua VLC doi ten VLC.exe -> VLCSetup.exe —
    # bo cai VLC tu nhan dien tien trinh dang chay theo ten file,
    # file dem trung ten vlc.exe khien no tuong VLC dang mo va tu
    # dong o che do im lang (ca thuc dia may "vila" 04/12/2026).
    @(
        @{ Id='UltraViewer'; File='UltraViewer.exe'; Url='https://www.ultraviewer.net/en/UltraViewer_setup_6.6_en.exe'; Publisher='(DucFabulous|Duc Fabulous|UltraViewer)'; Hash=''; Paths=@('UltraViewer\UltraViewer_Desktop.exe','UltraViewer\UltraViewer.exe'); Args=@('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/SP-') },
        @{ Id='Chrome'; File='Chrome.msi'; Url='https://dl.google.com/dl/chrome/install/googlechromestandaloneenterprise64.msi'; Publisher='Google (LLC|Inc)'; Hash=''; Paths=@('Google\Chrome\Application\chrome.exe'); Args=@() },
        @{ Id='7-Zip'; File='7zip.exe'; Url='https://github.com/ip7z/7zip/releases/download/26.06/7z2606-x64.exe'; Publisher=''; Hash='9B697F65ECC2D9B0152F5EE96D72DDE522A7827690349D9307935DACF40F42EC'; Paths=@('7-Zip\7z.exe'); Args=@('/S') },
        @{ Id='Notepad++'; File='NotepadPlusPlus.exe'; Url='https://github.com/notepad-plus-plus/notepad-plus-plus/releases/download/v8.9.9.1/npp.8.9.9.1.Installer.x64.exe'; Publisher=''; Hash='CE3267F5C4E7E42F847E00F4B20234DA6150647203033CDDE34A69593EFC3152'; Paths=@('Notepad++\notepad++.exe'); Args=@('/S') },
        @{ Id='VLC'; File='VLCSetup.exe'; Url='https://download.videolan.org/pub/videolan/vlc/3.0.21/win64/vlc-3.0.21-win64.exe'; Publisher=''; Hash='9742689A50E96DDC04D80CEFF046B28DA2BEEFD617BE18166F8C5E715EC60C59'; Paths=@('VideoLAN\VLC\vlc.exe'); Args=@('/S') },
        @{ Id='SumatraPDF'; File='SumatraPDF.exe'; Url='https://www.sumatrapdfreader.org/dl/rel/3.5.2/SumatraPDF-3.5.2-64-install.exe'; Publisher=''; Hash='2BE4A27B83830EA07C6671C3557673D509544E5F70FC6B2DC8CC4388B302C1F2'; Paths=@('SumatraPDF\SumatraPDF.exe'); Args=@('-s','-install') },
        @{ Id='UniKey'; File='UniKey.zip'; Url='https://www.unikey.org/assets/release/unikey46RC2-230919-win64.zip'; Publisher=''; Hash='667B8D31B0D85FDC2CA17D54C4EAB870BA7269063C1DD53ACEC7897A97AF04E3'; Paths=@(); Args=@(); Manual=$true; CheckFile='UniKeyNT.exe' }
    )
}
function Write-SetupLog([string]$Message) {
    Add-Content -LiteralPath $script:Log -Value ('{0:u} {1}' -f [DateTime]::UtcNow,$Message) -Encoding UTF8
}
function Find-InstalledApp($App) {
    # v0.7.34: tim them trong LOCALAPPDATA — co ung dung cai theo
    # nguoi dung (SumatraPDF) nen chi quet Program Files se bao thieu
    # file du bo cai da chay xong.
    foreach($root in @($env:ProgramW6432,$env:ProgramFiles,${env:ProgramFiles(x86)},$env:LOCALAPPDATA)) {
        if(!$root){continue}
        foreach($relative in $App.Paths) {
            $candidate=Join-Path $root $relative
            if(Test-Path -LiteralPath $candidate -PathType Leaf){return $candidate}
        }
    }
    return $null
}
function Assert-Installer($App,[string]$Path) {
    if($App.Hash) {
        if((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ne $App.Hash){throw 'SHA256 mismatch'}
    } else {
        $signature=Get-AuthenticodeSignature -LiteralPath $Path
        if($signature.Status -ne 'Valid' -or !$signature.SignerCertificate -or $signature.SignerCertificate.Subject -notmatch $App.Publisher) {
            throw "Invalid installer signature/publisher for $($App.Id)"
        }
    }
}
function Invoke-Installer([string]$Program,[string[]]$Arguments,[string]$PendingFile) {
    $process=Start-Process -FilePath $Program -ArgumentList $Arguments -WindowStyle Hidden -PassThru
    Set-Content -LiteralPath $PendingFile -Value $process.Id
    if(!$process.WaitForExit(900000)) {
        # Do not kill an active MSI transaction, reboot, or start a second copy.
        throw "Installer still running after 15 minutes (PID $($process.Id)); inspect before retry"
    }
    $process.Refresh()
    Remove-Item -LiteralPath $PendingFile -Force
    return $process.ExitCode
}
function Install-App($App) {
    $installed=Find-InstalledApp $App
    if($installed){Write-SetupLog "$($App.Id): already installed at $installed";return}
    $pending=Join-Path $script:Cache ($App.Id+'.running')
    if(Test-Path -LiteralPath $pending) {
        $processId=[int](Get-Content -LiteralPath $pending -Raw)
        if(Get-Process -Id $processId -ErrorAction SilentlyContinue){throw "Previous installer PID $processId is still running"}
        Remove-Item -LiteralPath $pending -Force
    }
    $target=Join-Path $script:Cache $App.File
    $part=Join-Path $script:Cache ('download-'+$App.File)
    # Ưu tiên bộ cài offline đã có sẵn trong Installers hoặc thư mục custom (v0.7.29)
    $customCandidate=if($script:Root){Join-Path (Join-Path $script:Root 'custom') $App.File}else{$null}
    $reuseReady=$false
    foreach($cand in @($target,$customCandidate)) {
        if($cand -and (Test-Path -LiteralPath $cand -PathType Leaf)) {
            try {
                Assert-Installer $App $cand
                if($cand -ne $target){Copy-Item -LiteralPath $cand -Destination $target -Force}
                Write-SetupLog "$($App.Id): using verified offline installer at $cand"
                $reuseReady=$true;break
            } catch {
                Write-SetupLog "$($App.Id): offline file at $cand rejected ($($_.Exception.Message)), falling back to download"
            }
        }
    }
    $lastError=''
    if(!$reuseReady) {
        for($attempt=1;$attempt -le 3;$attempt++) {
            try {
                Write-SetupLog "$($App.Id): downloading attempt $attempt"
                Invoke-WebRequest -UseBasicParsing -Uri $App.Url -OutFile $part -TimeoutSec 180
                Assert-Installer $App $part
                Move-Item -LiteralPath $part -Destination $target -Force
                $lastError='';break
            } catch { $lastError=$_.Exception.Message;Write-SetupLog "$($App.Id): $lastError";if($attempt -lt 3){Start-Sleep -Seconds 20} }
        }
    }
    if($lastError){throw $lastError}
    $arguments=$App.Args
    $program=$target
    if($App.Id -eq 'Chrome') {
        $program=Join-Path $env:SystemRoot 'System32\msiexec.exe'
        $arguments=@('/i',('"'+$target+'"'),'/qn','/norestart','/L*v',('"'+(Join-Path $script:Root 'Chrome-install.log')+'"'))
    } elseif($App.Id -eq 'UltraViewer') {
        $arguments+=('/LOG="'+(Join-Path $script:Root 'UltraViewer-install.log')+'"')
    }
    $code=Invoke-Installer $program $arguments $pending
    if($code -notin @(0,3010)){throw "Installer exit code $code"}
    if(!(Find-InstalledApp $App)){throw 'Installer returned success but application executable is missing'}
    Write-SetupLog "$($App.Id): installed, exit code $code"
}
function Set-UpdateNotification {
    # v0.7.70: offline trong WinPE da dat NoAutoUpdate=1 + AUOptions=2 +
    # vo hieu dich vu de OOBE khong tu 'Checking for updates'. Den first
    # logon thi go NoAutoUpdate, giu AUOptions=2 (hoi truoc khi tai) va
    # khoi phuc dich vu ve Manual.
    $path='HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU'
    if(!(Test-Path -LiteralPath $path)){New-Item -Path $path -Force | Out-Null}
    $policy=Get-ItemProperty -LiteralPath $path
    if($null -ne $policy.NoAutoUpdate){
        Remove-ItemProperty -LiteralPath $path -Name NoAutoUpdate -ErrorAction Stop
    }
    New-ItemProperty -LiteralPath $path -Name AUOptions -Value 2 -PropertyType DWord -Force -ErrorAction Stop | Out-Null
    foreach($svc in 'wuauserv','UsoSvc','WaaSMedicSvc'){
        try { Set-Service -Name $svc -StartupType Manual -ErrorAction Stop } catch {}
    }
    Write-SetupLog 'Windows Update: OOBE check was blocked offline; now AUOptions=2 (notify before download), services restored to Manual.'
}

function Install-PeTailscale {
    $installer=Join-Path $script:Root 'custom\tailscale-setup-1.104.7.exe'
    $hash=(Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash
    if($hash -ne 'F56D1BC9B154717DDA97DBC5CEC5722F42212383D096BCA4F3F69DC225DA2AA2'){throw 'Invalid installer'}
    $signature=Get-AuthenticodeSignature -LiteralPath $installer
    if($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '^CN=Tailscale Inc\.,'){throw 'Invalid signature'}
    Start-Process -FilePath $installer -ArgumentList '/passive','/norestart' -ErrorAction Stop
    Write-SetupLog 'Tailscale installer started. Check the tray icon and sign in manually.'
}

function Restore-StagedWifiProfiles([ValidateSet('WifiProfiles','PeWifi')][string]$Folder='WifiProfiles') {
    $wifiDir=Join-Path $script:Root $Folder
    if(!(Test-Path -LiteralPath $wifiDir -PathType Container)){return}
    try {
        Start-Service -Name 'wlansvc' -ErrorAction SilentlyContinue
        $xmls=@(Get-ChildItem -LiteralPath $wifiDir -Filter '*.xml' -File -ErrorAction SilentlyContinue)
        $pending=$xmls
        $tries=if($Folder -eq 'PeWifi'){4}else{1}
        for($round=0;$round -lt $tries -and $pending.Count;$round++){
            if($round){Start-Sleep -Seconds 5}
            $failed=@()
            foreach($x in $pending) {
                try {
                    $null=& netsh.exe wlan add profile ('filename='+$x.FullName) 'user=all' 2>&1
                    if($LASTEXITCODE -ne 0){$failed+=$x}
                } catch {$failed+=$x}
            }
            $pending=$failed
        }
        $ok=$xmls.Count-$pending.Count
        $activeFile=Join-Path $wifiDir 'active_ssid.txt'
        if(Test-Path -LiteralPath $activeFile -PathType Leaf) {
            $ssid=(Get-Content -LiteralPath $activeFile -Raw -ErrorAction SilentlyContinue).Trim()
            if($ssid){$null=& netsh.exe wlan connect ('name='+$ssid) 2>&1}
        }
        Write-SetupLog "Wi-Fi post-check: imported $ok/$($xmls.Count) profile(s)"
    } catch {
        Write-SetupLog "Wi-Fi post-check warning: $($_.Exception.Message)"
    } finally {
        # Luôn xoá sạch file XML chứa mật khẩu Wi-Fi ngay sau khi nạp
        Get-ChildItem -LiteralPath $wifiDir -File -Force -ErrorAction SilentlyContinue | ForEach-Object {
            try {Set-Content -LiteralPath $_.FullName -Value '' -NoNewline -ErrorAction SilentlyContinue}catch{}
            Remove-Item -LiteralPath $_.FullName -Force -ErrorAction SilentlyContinue
        }
        Remove-Item -LiteralPath $wifiDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
function Start-UltraViewerDesktop {
    try {
        Start-Service -Name 'UltraViewService' -ErrorAction SilentlyContinue
        $uv=(Get-AppCatalogue) | Where-Object {$_.Id -eq 'UltraViewer'} | Select-Object -First 1
        $exe=if($uv){Find-InstalledApp $uv}else{$null}
        if($exe -and !(Get-Process -Name 'UltraViewer_Desktop','UltraViewer' -ErrorAction SilentlyContinue)) {
            Start-Process -FilePath $exe -ErrorAction SilentlyContinue | Out-Null
            Write-SetupLog "Started UltraViewer desktop window ($exe)"
        }
    } catch {
        Write-SetupLog "Could not auto-start UltraViewer UI: $($_.Exception.Message)"
    }
}
function Install-ManualApp($App) {
    # Ung dung khong co ban cai silent (v0.7.32): tai ban chinh hang
    # ve, doi chieu SHA256, giai nen san vao ProgramData\QSU\Manual\<Id>
    # kem ghi chu CAN-CAI-TAY.txt — nguoi dung chi viec chay file trong
    # do. Trang thai tra ve la 'manual', KHONG tinh la loi.
    $dir=Join-Path (Join-Path $script:Root 'Manual') $App.Id
    New-Item -ItemType Directory -Path $dir -Force | Out-Null
    $check=Join-Path $dir $App.CheckFile
    if(Test-Path -LiteralPath $check -PathType Leaf){Write-SetupLog "$($App.Id): already prepared for manual install at $dir";return}
    $target=Join-Path $script:Cache $App.File
    $part=Join-Path $script:Cache ('download-'+$App.File)
    $ready=$false
    if(Test-Path -LiteralPath $target -PathType Leaf) {
        try {Assert-Installer $App $target;$ready=$true}
        catch {Write-SetupLog "$($App.Id): cached file rejected ($($_.Exception.Message)), falling back to download"}
    }
    if(!$ready) {
        $lastError=''
        for($attempt=1;$attempt -le 3;$attempt++) {
            try {
                Write-SetupLog "$($App.Id): downloading (manual) attempt $attempt"
                Invoke-WebRequest -UseBasicParsing -Uri $App.Url -OutFile $part -TimeoutSec 180
                Assert-Installer $App $part
                Move-Item -LiteralPath $part -Destination $target -Force
                $lastError='';break
            } catch { $lastError=$_.Exception.Message;Write-SetupLog "$($App.Id): $lastError";if($attempt -lt 3){Start-Sleep -Seconds 20} }
        }
        if($lastError){throw $lastError}
    }
    Expand-Archive -LiteralPath $target -DestinationPath $dir -Force
    if(!(Test-Path -LiteralPath $check -PathType Leaf)){throw "Manual package extracted but $($App.CheckFile) missing in $dir"}
    Set-Content -LiteralPath (Join-Path $dir 'CAN-CAI-TAY.txt') -Value "Ung dung nay khong co ban cai silent.`r`nChay file $($App.CheckFile) trong thu muc nay de dung ngay (ban portable), hoac cai dat thu cong theo nhu cau." -Encoding UTF8
    Write-SetupLog "$($App.Id): downloaded and extracted to $dir - MANUAL step required (no silent installer)"
}
function Install-AppBatch {
    $results=@()
    foreach($app in Get-AppCatalogue) {
        if($app.Manual) {
            try {Install-ManualApp $app;$results+=@{app=$app.Id;status='manual'}}
            catch {$results+=@{app=$app.Id;status='failed';error=$_.Exception.Message};Write-SetupLog "$($app.Id): FAILED: $($_.Exception.Message)"}
        } else {
            try {Install-App $app;$results+=@{app=$app.Id;status='installed'}}
            catch {$results+=@{app=$app.Id;status='failed';error=$_.Exception.Message};Write-SetupLog "$($app.Id): FAILED: $($_.Exception.Message)"}
        }
    }
    return $results
}

function Set-OptimizationPreset {
    # v0.7.70 preset toi uu sau cai (anh dan: toi uu RAM, dich vu
    # theo doi, quang cao bo het). An toan + rollback duoc: chi
    # policy registry + 4 dich vu theo doi/khong thiet yeu.
    # KHONG dung Windows Update/Defender/dich vu he thong nguy hiem.
    $reg = @(
        # Telemetry/diagnostics tracking
        @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection','AllowTelemetry',1),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy','TailoredExperiencesWithDiagnosticDataEnabled',0),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo','Enabled',0),
        @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\System','PublishUserActivities',0),
        @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\System','UploadUserActivities',0),
        # Quang cao/goi y Start, Lock, Settings, Explorer
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager','SubscribedContent-338393Enabled',0),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager','SubscribedContent-353694Enabled',0),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager','SubscribedContent-353696Enabled',0),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager','SubscribedContent-338387Enabled',0),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager','SystemPaneSuggestionsEnabled',0),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced','Start_IrisRecommendations',0),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced','ShowSyncProviderNotifications',0),
        # Copilot / Widgets / News
        @('HKCU:\Software\Policies\Microsoft\Windows\WindowsCopilot','TurnOffWindowsCopilot',1),
        @('HKLM:\SOFTWARE\Policies\Microsoft\Dsh','AllowNewsAndInterests',0),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced','TaskbarDa',0),
        @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced','TaskbarMn',0)
    )
    foreach($item in $reg){
        try {
            if(!(Test-Path -LiteralPath $item[0])){New-Item -Path $item[0] -Force | Out-Null}
            New-ItemProperty -LiteralPath $item[0] -Name $item[1] -Value $item[2] -PropertyType DWord -Force -ErrorAction Stop | Out-Null
            Write-SetupLog ("Optimize: {0}\{1}={2}" -f $item[0],$item[1],$item[2])
        } catch { Write-SetupLog ("Optimize failed: {0}\{1}" -f $item[0],$item[1]) }
    }
    # Dich vu theo doi/khong thiet yeu: giam RAM nen.
    # Rollback: Set-Service <ten> -StartupType Manual
    foreach($svc in 'DiagTrack','dmwappushservice','RetailDemo','MapsBroker'){
        try {
            Stop-Service -Name $svc -Force -ErrorAction SilentlyContinue
            Set-Service -Name $svc -StartupType Disabled -ErrorAction Stop
            Write-SetupLog "Optimize: service $svc disabled."
        } catch { Write-SetupLog "Optimize: service $svc could not be disabled." }
    }
}

function Invoke-DesktopOptions {
    try {Set-OptimizationPreset}catch{Write-SetupLog 'Optimization preset could not be applied.'}
    if($NotifyUpdates){
        try {Set-UpdateNotification}catch{Write-SetupLog 'Windows Update policy could not be set.'}
    }
    if($PeWifi){Restore-StagedWifiProfiles 'PeWifi'}else{Restore-StagedWifiProfiles}
    if($InstallTailscale){
        try {Install-PeTailscale}catch{Write-SetupLog 'Tailscale setup failed. Check the signed installer and network.'}
    }
}

function Invoke-PostInstall {
    if(![Environment]::Is64BitOperatingSystem){throw 'Only Windows x64 is supported'}
    $identity=[Security.Principal.WindowsIdentity]::GetCurrent()
    if(!(New-Object Security.Principal.WindowsPrincipal($identity)).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){throw 'Administrator privileges required'}
    $script:Root=Join-Path $env:ProgramData 'QSU'
    $script:Cache=Join-Path $script:Root 'Installers'
    New-Item -ItemType Directory -Path $script:Cache -Force | Out-Null
    $script:Log=Join-Path $script:Root 'PostInstall.log'
    $mutex=New-Object Threading.Mutex($false,'Global\QSU-PostInstall-Apps')
    $owns=$false
    try {
        try {$owns=$mutex.WaitOne(0)}catch [Threading.AbandonedMutexException]{$owns=$true}
        if(!$owns){return}
        # Dong dau phien ban o dau log (chuoi nay phai khop qsu_common::VERSION trong rust/qsu_common/src/lib.rs)
        Write-SetupLog 'QSU Utility Rebuild v0.7.70 - PostInstall'
        Write-SetupLog ('Starting automatic application setup: '+((Get-AppCatalogue | ForEach-Object {$_.Id}) -join ', '))
        Invoke-DesktopOptions
        # FirstLogonCommands is elevated. Retry under this same admin account,
        # only while logged on, every five minutes for one hour and at next logon.
        # A persistent attempt cap prevents an indefinitely repeating task.
        $taskName='QSU-PostInstall-Apps'
        $attemptFile=Join-Path $script:Root 'PostInstall-attempts.txt'
        $attempt=0
        if(Test-Path -LiteralPath $attemptFile){$attempt=[int](Get-Content -LiteralPath $attemptFile -Raw)}
        if($attempt -ge 12){
            Write-SetupLog 'Application retry limit reached; only notification delivery may continue'
            $finished=$true
            try {
                $previous=Get-Content -LiteralPath (Join-Path $script:Root 'PostInstall-status.json') -Raw | ConvertFrom-Json
                $finished=Send-SetupNotification @($previous)
            } catch {Write-SetupLog 'Could not deliver final status; inspect local configuration'}
            if($finished){Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction SilentlyContinue}
            return
        }
        Set-Content -LiteralPath $attemptFile -Value ($attempt+1)
        try {
            $action=New-ScheduledTaskAction -Execute "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -Argument ('-NoProfile -ExecutionPolicy Bypass -File "'+$PSCommandPath+'"')
            $trigger=@((New-ScheduledTaskTrigger -AtLogOn -User $identity.Name),(New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(5) -RepetitionInterval (New-TimeSpan -Minutes 5) -RepetitionDuration (New-TimeSpan -Hours 1)))
            $principal=New-ScheduledTaskPrincipal -UserId $identity.Name -LogonType Interactive -RunLevel Highest
            $settings=New-ScheduledTaskSettingsSet -StartWhenAvailable -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances IgnoreNew -ExecutionTimeLimit (New-TimeSpan -Hours 2)
            Register-ScheduledTask -TaskName $taskName -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null
        } catch {Write-SetupLog "Could not register retry task: $($_.Exception.Message)"}
        [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
        $results=@(Install-AppBatch)
        Start-UltraViewerDesktop
        $results | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $script:Root 'PostInstall-status.json') -Encoding UTF8
        if(@($results | Where-Object {$_.status -eq 'failed'}).Count -eq 0) {
            # Completion sequence (v0.7.39): everything installed ->
            # clear the downloaded-installer cache -> write the final
            # log lines -> send the completion report to Telegram +
            # Zalo relay. The cache is $script:Cache (Installers); the
            # Telegram outbox and the status file live in Root and are
            # NOT touched, and manual apps are already extracted into
            # Manual\<Id>, so clearing the cache loses nothing.
            try {
                Get-ChildItem -LiteralPath $script:Cache -Force -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
                Write-SetupLog 'Installer cache cleared after completion'
            } catch {Write-SetupLog 'Could not clear installer cache'}
            Write-SetupLog 'All applications processed (installed silently or prepared for manual install). No forced restart.'
            $notified=$false
            try {$notified=Send-SetupNotification $results}catch{Write-SetupLog 'Telegram worker failed; application setup remains complete'}
            try {if(Get-Command Send-RelaySetupNotification -ErrorAction SilentlyContinue){$null=Send-RelaySetupNotification $results}}catch{Write-SetupLog 'Relay notification worker failed'}
            if($notified){Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction SilentlyContinue}
        } else {
            Write-SetupLog 'Some applications failed; retry pending. Other completed installations are preserved.'
            if($attempt -ge 11){
                try {$null=Send-SetupNotification $results}catch{Write-SetupLog 'Telegram final failure notification pending'}
                try {if(Get-Command Send-RelaySetupNotification -ErrorAction SilentlyContinue){$null=Send-RelaySetupNotification $results}}catch{}
            }
        }
    } finally {if($owns){$mutex.ReleaseMutex()};$mutex.Dispose()}
}
if(!$LibraryOnly){Invoke-PostInstall}
