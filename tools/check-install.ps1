# VigilLocal kurulumunun durumunu gösterir (hiçbir şeyi değiştirmez).
$exe = Join-Path $env:LOCALAPPDATA 'Programs\VigilLocal\VigilLocal.exe'
$run = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue).VigilLocal
$lnk = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\VigilLocal.lnk'
Write-Host "Program dosyası      :" (Test-Path $exe) $exe
Write-Host "Başlat menüsü kısayol:" (Test-Path $lnk)
Write-Host "Otomatik başlatma    :" $run
$procs = Get-Process VigilLocal -ErrorAction SilentlyContinue
Write-Host "Çalışan kopya sayısı :" ($procs | Measure-Object).Count
$procs | ForEach-Object { Write-Host "  -" $_.Id $_.Path }
$console = Get-Process -Name conhost, WindowsTerminal, cmd -ErrorAction SilentlyContinue |
    Where-Object { $_.Parent.Id -in $procs.Id }
Write-Host "VigilLocal'a bağlı konsol penceresi:" (($console | Measure-Object).Count)
try {
    $h = Invoke-RestMethod -Uri 'http://127.0.0.1:8765/health' -TimeoutSec 2
    Write-Host "Yerel motor          :" $h.status "(kural sürümü" $h.rules_version ")"
} catch { Write-Host "Yerel motor          : cevap yok" }
