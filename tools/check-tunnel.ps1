# Kalkan tünelinin gerçekten çalıştığını Windows'un kendi DNS çözücüsüyle doğrular (hiçbir şeyi değiştirmez).
$rule = Get-DnsClientNrptRule | Where-Object { $_.Comment -eq 'VigilLocal' }
$task = Get-ScheduledTask -TaskName 'VigilLocal Kalkan Bekcisi' -ErrorAction SilentlyContinue
$mark = (Get-ItemProperty 'HKLM:\SOFTWARE\VigilLocal' -ErrorAction SilentlyContinue).KalkanTuneli
Write-Host "Yönlendirme kuralı (NRPT) :" ($(if ($rule) { "VAR -> " + ($rule.NameServers -join ',') } else { 'yok' }))
Write-Host "Bekçi görev              :" ($(if ($task) { $task.State } else { 'görünmüyor (SYSTEM görevi; normal kullanıcıdan gizlidir)' }))
Write-Host "Yönetici işareti         :" $mark
Clear-DnsClientCache
foreach ($name in 'ptt-odeme-tr.xyz', 'www.google.com', 'www.turkiye.gov.tr') {
    try {
        $ip = (Resolve-DnsName -Name $name -Type A -ErrorAction Stop | Where-Object IPAddress | Select-Object -First 1).IPAddress
        Write-Host ("{0,-22}: çözüldü ({1})" -f $name, $ip)
    } catch {
        Write-Host ("{0,-22}: ENGELLENDİ / çözülemedi" -f $name)
    }
}
try {
    $r = Invoke-WebRequest -Uri 'https://www.google.com' -UseBasicParsing -TimeoutSec 8
    Write-Host "İnternet                 : çalışıyor (HTTP" $r.StatusCode ")"
} catch { Write-Host "İnternet                 : SORUN -" $_.Exception.Message }
