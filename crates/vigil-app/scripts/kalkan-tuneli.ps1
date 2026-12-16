param([ValidateSet('Enable', 'Disable')][string]$Mode, [string]$WatchdogB64 = '')
# VigilLocal kalkan tüneli: yönetici izniyle (UAC) bir kez çalışır.
# Enable : HKLM işareti + her dakika çalışan bekçi görev (SYSTEM). Bekçi, kalkan cevap veriyorsa
#          "tüm DNS soruları önce 127.0.0.2'ye" kuralını (NRPT) ekler, vermiyorsa kaldırır (internet hep çalışır).
# Disable: görev, işaret ve kural kaldırılır; DNS önbelleği temizlenir.
$ErrorActionPreference = 'Stop'
$TaskName = 'VigilLocal Kalkan Bekcisi'
$RegPath = 'HKLM:\SOFTWARE\VigilLocal'

function Remove-VigilRules {
    Get-DnsClientNrptRule | Where-Object { $_.Comment -eq 'VigilLocal' } |
        ForEach-Object { Remove-DnsClientNrptRule -Name $_.Name -Force }
}

if ($Mode -eq 'Enable') {
    if (-not $WatchdogB64) { throw 'Bekçi görev içeriği eksik.' }
    New-Item -Path $RegPath -Force | Out-Null
    Set-ItemProperty -Path $RegPath -Name 'KalkanTuneli' -Value 1 -Type DWord
    $action = New-ScheduledTaskAction -Execute 'powershell.exe' `
        -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -EncodedCommand $WatchdogB64"
    $triggers = @(
        (New-ScheduledTaskTrigger -AtStartup),
        (New-ScheduledTaskTrigger -Once -At (Get-Date).AddSeconds(30) -RepetitionInterval (New-TimeSpan -Minutes 1) -RepetitionDuration (New-TimeSpan -Days 3650))
    )
    $principal = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
    $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
        -ExecutionTimeLimit (New-TimeSpan -Minutes 1) -MultipleInstances IgnoreNew -StartWhenAvailable
    Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $triggers -Principal $principal `
        -Settings $settings -Description 'VigilLocal kalkan tünelini denetler; kalkan yanıt vermezse interneti açık tutar.' -Force | Out-Null
    Start-ScheduledTask -TaskName $TaskName
}
else {
    Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false -ErrorAction SilentlyContinue
    Remove-ItemProperty -Path $RegPath -Name 'KalkanTuneli' -ErrorAction SilentlyContinue
    Remove-VigilRules
    Clear-DnsClientCache
}
