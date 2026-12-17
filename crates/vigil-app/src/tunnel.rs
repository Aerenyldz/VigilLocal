//! Kalkan tüneli (sistem geneli DNS kalkanı): 127.0.0.2:53'te çalışır; bilgisayarın o an kullandığı DNS
//! sunucusuna iletir. Açma/kapama yönetici izni (UAC) ister: Windows'a "tüm DNS soruları önce buraya" kuralını
//! bir bekçi görev ekler. Bekçi, kalkan yanıt vermezse kuralı kaldırır; böylece internet asla kesilmez.

use base64::Engine;
use serde::Serialize;
use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;
use vigil_core::Vault;
use vigil_daemon::dnsshield::{self, ShieldConfig, ShieldHandle};
use vigil_daemon::events::{now_ms, EngineEvent};

pub const SHIELD_ADDR: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 2)), 53);
/// SplitWire'ın kurduğu dnscrypt-proxy gibi yerel şifreli DNS; asıl sunucular cevap vermezse son çare.
const LOCAL_FALLBACK: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 53);

const TUNNEL_SCRIPT: &str = include_str!("../scripts/kalkan-tuneli.ps1");
const WATCHDOG_SCRIPT: &str = include_str!("../scripts/kalkan-bekci.ps1");

#[derive(Debug, Clone, Serialize)]
pub struct TunnelStatus {
    /// Kullanıcı tüneli açtı mı (yönetici işareti).
    pub enabled: bool,
    /// Kalkan bu bilgisayarda dinliyor mu.
    pub running: bool,
    /// Son 2 dakikada sistemden soru geldi mi (yani Windows gerçekten tünelden geçiriyor mu).
    pub active: bool,
    pub queries: u64,
    pub blocked: u64,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Tunnel {
    pub handle: Mutex<Option<ShieldHandle>>,
    pub error: Mutex<Option<String>>,
    pub exceptions: Arc<RwLock<HashSet<String>>>,
}

impl Tunnel {
    pub fn status(&self) -> TunnelStatus {
        let handle = self.handle.lock().unwrap().clone();
        let (queries, blocked, last) = handle
            .as_ref()
            .map(|h| {
                (
                    h.stats.queries.load(Ordering::Relaxed),
                    h.stats.blocked.load(Ordering::Relaxed),
                    h.stats.last_query_ms.load(Ordering::Relaxed),
                )
            })
            .unwrap_or_default();
        let enabled = enabled_marker();
        TunnelStatus {
            enabled,
            running: handle.is_some(),
            active: enabled && last > 0 && now_ms().saturating_sub(last) < 120_000,
            queries,
            blocked,
            error: self.error.lock().unwrap().clone(),
        }
    }
}

/// Yönetici işareti: HKLM\SOFTWARE\VigilLocal\KalkanTuneli = 1 (yalnızca yöneticiler yazabilir).
pub fn enabled_marker() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey("SOFTWARE\\VigilLocal")
        .and_then(|k| k.get_value::<u32, _>("KalkanTuneli"))
        .map(|v| v == 1)
        .unwrap_or(false)
}

/// Kalkanı başlatır. 127.0.0.2:53 doluysa hata kaydedilir; uygulamanın geri kalanı çalışmaya devam eder.
pub async fn start(tunnel: &Tunnel, vault: Arc<Vault>, events: broadcast::Sender<EngineEvent>) {
    let cfg = ShieldConfig {
        bind: SHIELD_ADDR,
        upstreams: Arc::new(cached_upstreams),
        vault,
        events: Some(events),
        exceptions: Arc::clone(&tunnel.exceptions),
    };
    match dnsshield::serve(cfg).await {
        Ok(h) => *tunnel.handle.lock().unwrap() = Some(h),
        Err(e) => {
            *tunnel.error.lock().unwrap() =
                Some(format!("Kalkan tüneli başlatılamadı ({SHIELD_ADDR} kullanımda olabilir): {e}"))
        }
    }
}

fn upstream_cache_ttl(has_adapter_dns: bool) -> Duration {
    // Uyku dönüşü Wi-Fi henüz bağlanmadıysa boş listeyi 30 sn kilitleme; 2 sn sonra tekrar bak.
    if has_adapter_dns { Duration::from_secs(30) } else { Duration::from_secs(2) }
}

fn cached_upstreams() -> Vec<SocketAddr> {
    static CACHE: Mutex<Option<(Instant, bool, Vec<SocketAddr>)>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    if let Some((at, has_adapter, list)) = c.as_ref() {
        if at.elapsed() < upstream_cache_ttl(*has_adapter) {
            return list.clone();
        }
    }
    let mut list = active_dns_servers();
    list.retain(|s| *s != SHIELD_ADDR && *s != LOCAL_FALLBACK);
    let has_adapter = !list.is_empty();
    list.push(LOCAL_FALLBACK);
    *c = Some((Instant::now(), has_adapter, list.clone()));
    list
}

/// Açık (bağlı) ağ bağdaştırıcılarının DNS sunucuları, Windows'tan (GetAdaptersAddresses). IPv4 önce.
#[cfg(windows)]
fn active_dns_servers() -> Vec<SocketAddr> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST, GAA_FLAG_SKIP_UNICAST,
        IP_ADAPTER_ADDRESSES_LH,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6};

    let mut size: u32 = 32 * 1024;
    let mut buf: Vec<u64> = vec![0; (size as usize) / 8];
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_UNICAST;
    let mut rc = unsafe {
        GetAdaptersAddresses(AF_UNSPEC as u32, flags, std::ptr::null(), buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH, &mut size)
    };
    if rc == 111 {
        // ERROR_BUFFER_OVERFLOW: istenen boyutla tekrar dene.
        buf = vec![0; (size as usize).div_ceil(8)];
        rc = unsafe {
            GetAdaptersAddresses(AF_UNSPEC as u32, flags, std::ptr::null(), buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH, &mut size)
        };
    }
    if rc != 0 {
        return vec![];
    }
    let (mut v4, mut v6) = (Vec::new(), Vec::new());
    let mut adapter = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !adapter.is_null() {
        let a = unsafe { &*adapter };
        let up = a.OperStatus == 1; // IfOperStatusUp
        let loopback = a.IfType == 24; // IF_TYPE_SOFTWARE_LOOPBACK
        if up && !loopback {
            let mut dns = a.FirstDnsServerAddress;
            while !dns.is_null() {
                let d = unsafe { &*dns };
                let sa = d.Address.lpSockaddr;
                if !sa.is_null() {
                    let family = unsafe { (*sa).sa_family };
                    if family == AF_INET {
                        let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                        let ip = Ipv4Addr::from(u32::from_be(unsafe { sin.sin_addr.S_un.S_addr }));
                        if !ip.is_loopback() && !ip.is_unspecified() {
                            v4.push(SocketAddr::new(IpAddr::V4(ip), 53));
                        }
                    } else if family == AF_INET6 {
                        let sin6 = unsafe { &*(sa as *const SOCKADDR_IN6) };
                        let ip = Ipv6Addr::from(unsafe { sin6.sin6_addr.u.Byte });
                        // Bağlantı-yerel (fe80::) ve site-yerel (fec0::) adresler kapsam bilgisi ister; atlanır.
                        let seg0 = ip.segments()[0];
                        let scoped = (seg0 & 0xffc0) == 0xfe80 || (seg0 & 0xffc0) == 0xfec0;
                        if !ip.is_loopback() && !scoped {
                            v6.push(SocketAddr::new(IpAddr::V6(ip), 53));
                        }
                    }
                }
                dns = d.Next;
            }
        }
        adapter = a.Next;
    }
    let mut out = Vec::new();
    for s in v4.into_iter().chain(v6) {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

#[cfg(not(windows))]
fn active_dns_servers() -> Vec<SocketAddr> {
    vec![]
}

fn encode_ps(script: &str) -> String {
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    base64::engine::general_purpose::STANDARD.encode(utf16)
}

/// Yönetici izniyle (UAC) tüneli açar/kapatır. Betik diske yazılmaz, uygulamanın içinden verilir.
pub fn set_enabled_elevated(enable: bool) -> Result<(), String> {
    let command = if enable {
        format!("& {{\n{TUNNEL_SCRIPT}\n}} -Mode Enable -WatchdogB64 '{}'", encode_ps(WATCHDOG_SCRIPT))
    } else {
        format!("& {{\n{TUNNEL_SCRIPT}\n}} -Mode Disable")
    };
    let params = format!("-NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -EncodedCommand {}", encode_ps(&command));
    let code = run_elevated("powershell.exe", &params)?;
    if code != 0 {
        return Err(format!("Kalkan tüneli ayarlanamadı (çıkış kodu {code})."));
    }
    flush_dns_cache();
    Ok(())
}

#[cfg(windows)]
fn run_elevated(file: &str, params: &str) -> Result<u32, String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (verb, file, params) = (wide("runas"), wide(file), wide(params));
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = 0; // SW_HIDE
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err("Yönetici izni verilmedi; kalkan tüneli değiştirilmedi.".into());
    }
    if info.hProcess.is_null() {
        return Err("İşlem başlatılamadı.".into());
    }
    let mut code: u32 = 1;
    unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
    }
    Ok(code)
}

#[cfg(not(windows))]
fn run_elevated(_file: &str, _params: &str) -> Result<u32, String> {
    Err("Yalnızca Windows'ta desteklenir.".into())
}

/// Windows'un DNS önbelleğini temizler (yönetici izni gerekmez); "güveniyorum" sonrası hemen açılsın diye.
pub fn flush_dns_cache() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("ipconfig").arg("/flushdns").creation_flags(0x0800_0000).status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevated_command_fits_windows_command_line_limit() {
        let command = format!("& {{\n{TUNNEL_SCRIPT}\n}} -Mode Enable -WatchdogB64 '{}'", encode_ps(WATCHDOG_SCRIPT));
        let params = format!("-NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -EncodedCommand {}", encode_ps(&command));
        assert!(params.len() < 32_000, "komut satırı çok uzun: {}", params.len());
    }

    #[test]
    fn upstreams_never_point_back_to_the_shield_and_end_with_local_fallback() {
        let list = cached_upstreams();
        eprintln!("bulunan DNS sunuculari: {list:?}");
        assert!(!list.contains(&SHIELD_ADDR));
        assert_eq!(list.last(), Some(&LOCAL_FALLBACK));
    }

    #[test]
    fn empty_adapter_dns_uses_short_cache_ttl_for_wake_recovery() {
        assert!(upstream_cache_ttl(false) <= Duration::from_secs(2));
        assert_eq!(upstream_cache_ttl(true), Duration::from_secs(30));
    }
}
