$ErrorActionPreference = 'SilentlyContinue'
# VigilLocal bekçi görev (SYSTEM, dakikada bir). Kalkan tüneli açık, VigilLocal çalışıyor ve 127.0.0.2
# gerçek sağlık kaydını (127.0.0.2) dönüyorsa NRPT kuralını ekler; kapalıysa ya da araya başka bir DNS
# aracı (örn. YogaDNS) girdiyse kuralı kaldırır (fail-open: internet asla kesilmez ve döngüye girmez).
$on = (Get-ItemProperty 'HKLM:\SOFTWARE\VigilLocal').KalkanTuneli -eq 1

function Test-Shield {
    if (-not (Get-Process VigilLocal -ErrorAction SilentlyContinue)) { return $false }
    $u = New-Object System.Net.Sockets.UdpClient
    try {
        $u.Client.ReceiveTimeout = 1500
        $ascii = [Text.Encoding]::ASCII
        $q = [byte[]](0x56, 0x4C, 0x01, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0, 6) + $ascii.GetBytes('health') +
             [byte[]](10) + $ascii.GetBytes('vigillocal') + [byte[]](7) + $ascii.GetBytes('invalid') + [byte[]](0, 0, 1, 0, 1)
        [void]$u.Send($q, $q.Length, '127.0.0.2', 53)
        $ep = New-Object System.Net.IPEndPoint([System.Net.IPAddress]::Any, 0)
        $r = $u.Receive([ref]$ep)
        if ($r.Length -lt 16) { return $false }
        if ($r[0] -ne 0x56 -or $r[1] -ne 0x4C) { return $false }
        if (($r[3] -band 0x0F) -ne 0) { return $false }
        if ((($r[6] -shl 8) -bor $r[7]) -lt 1) { return $false }
        return ($r[-4] -eq 127 -and $r[-3] -eq 0 -and $r[-2] -eq 0 -and $r[-1] -eq 2)
    } catch { return $false } finally { $u.Close() }
}

$rules = @(Get-DnsClientNrptRule | Where-Object { $_.Comment -eq 'VigilLocal' })
$alive = $on -and (Test-Shield)
if ($on -and -not $alive -and (Get-Process VigilLocal -ErrorAction SilentlyContinue)) {
    Start-Sleep -Seconds 2
    $alive = Test-Shield
}

if ($on -and $alive -and $rules.Count -eq 0) {
    Add-DnsClientNrptRule -Namespace '.' -NameServers '127.0.0.2' -Comment 'VigilLocal'
    Clear-DnsClientCache
}
elseif ($rules.Count -gt 0 -and -not ($on -and $alive)) {
    $rules | ForEach-Object { Remove-DnsClientNrptRule -Name $_.Name -Force }
    Clear-DnsClientCache
}
