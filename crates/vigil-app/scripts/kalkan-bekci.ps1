$ErrorActionPreference = 'SilentlyContinue'
# VigilLocal bekçi görev (SYSTEM, dakikada bir). Kalkan tüneli açık ve 127.0.0.2 cevap veriyorsa NRPT kuralını
# ekler; kapalıysa ya da kalkan iki denemede de cevap vermezse kuralı kaldırır (fail-open: internet asla kesilmez).
$on = (Get-ItemProperty 'HKLM:\SOFTWARE\VigilLocal').KalkanTuneli -eq 1

function Test-Shield {
    $u = New-Object System.Net.Sockets.UdpClient
    try {
        $u.Client.ReceiveTimeout = 1500
        $ascii = [Text.Encoding]::ASCII
        $q = [byte[]](0x56, 0x4C, 0x01, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0, 6) + $ascii.GetBytes('health') +
             [byte[]](10) + $ascii.GetBytes('vigillocal') + [byte[]](7) + $ascii.GetBytes('invalid') + [byte[]](0, 0, 1, 0, 1)
        [void]$u.Send($q, $q.Length, '127.0.0.2', 53)
        $ep = New-Object System.Net.IPEndPoint([System.Net.IPAddress]::Any, 0)
        [void]$u.Receive([ref]$ep)
        return $true
    } catch { return $false } finally { $u.Close() }
}

$rules = @(Get-DnsClientNrptRule | Where-Object { $_.Comment -eq 'VigilLocal' })
$alive = Test-Shield
if (-not $alive) { Start-Sleep -Seconds 2; $alive = Test-Shield }

if ($on -and $alive -and $rules.Count -eq 0) {
    Add-DnsClientNrptRule -Namespace '.' -NameServers '127.0.0.2' -Comment 'VigilLocal'
    Clear-DnsClientCache
}
elseif ($rules.Count -gt 0 -and -not ($on -and $alive)) {
    $rules | ForEach-Object { Remove-DnsClientNrptRule -Name $_.Name -Force }
    Clear-DnsClientCache
}
