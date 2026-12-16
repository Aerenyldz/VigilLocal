# VigilLocal'ı bu kullanıcı için kurar (yönetici izni gerekmez) ya da kaldırır.
#   Kurulum:  powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\install-windows.ps1
#   Kaldırma: powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\install-windows.ps1 -Uninstall
# Yaptıkları: programı %LOCALAPPDATA%\Programs\VigilLocal'a kopyalar, Başlat menüsüne kısayol koyar,
# oturum açılınca tepside gizli başlaması için HKCU\...\Run kaydı ekler ve uygulamayı başlatır.
param([switch]$Uninstall)
$ErrorActionPreference = 'Stop'

$repo      = Split-Path -Parent $PSScriptRoot
$source    = Join-Path $repo 'target\release\VigilLocal.exe'
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\VigilLocal'
$exe       = Join-Path $installDir 'VigilLocal.exe'
$dataDir   = Join-Path $env:LOCALAPPDATA 'com.vigillocal.app'
$shortcut  = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\VigilLocal.lnk'
$runKey    = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

# Çalışan kopyayı (yalnızca kurulu VigilLocal'ı) kapat ki dosya güncellenebilsin.
Get-Process VigilLocal -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -eq $exe } |
    Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 500

if ($Uninstall) {
    Remove-ItemProperty -Path $runKey -Name 'VigilLocal' -ErrorAction SilentlyContinue
    Remove-Item $shortcut -ErrorAction SilentlyContinue
    Remove-Item $installDir -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host 'VigilLocal kaldırıldı. (Ayarlar klasörü korunur:' $dataDir ')'
    return
}

if (-not (Test-Path $source)) {
    throw "Önce release sürümünü derle: cargo build --release -p vigil-app  (bulunamadı: $source)"
}

New-Item -ItemType Directory -Force -Path $installDir | Out-Null
New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
Copy-Item $source $exe -Force

# İndirildiyse popüler site listesini uygulamanın kendi klasörüne koy.
$tranco = Join-Path $repo 'brand-vault\tranco\tranco_top100k.txt'
if (Test-Path $tranco) { Copy-Item $tranco (Join-Path $dataDir 'tranco_top100k.txt') -Force }

# Başlat menüsü kısayolu
$shell = New-Object -ComObject WScript.Shell
$lnk = $shell.CreateShortcut($shortcut)
$lnk.TargetPath = $exe
$lnk.WorkingDirectory = $installDir
$lnk.Description = 'VigilLocal - yerel oltalama kalkanı'
$lnk.Save()

# Oturum açılınca tepside gizli başla (uygulamadaki "otomatik başlat" anahtarıyla aynı kayıt).
New-ItemProperty -Path $runKey -Name 'VigilLocal' -Value "`"$exe`" --hidden" -PropertyType String -Force | Out-Null

Start-Process -FilePath $exe
Write-Host "VigilLocal kuruldu ve başlatıldı: $exe"
Write-Host 'Başlat menüsünde "VigilLocal" olarak bulabilirsin; bilgisayar açılınca kendiliğinden başlar.'
