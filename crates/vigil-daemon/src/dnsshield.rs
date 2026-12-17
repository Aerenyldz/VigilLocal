//! Kalkan tüneli: bilgisayardaki her programın "şu siteye bağlanmak istiyorum" (DNS) sorusu önce buraya gelir.
//! Sahte site ise "böyle bir yer yok" (NXDOMAIN) cevabı verilir; değilse soru, kullanıcının zaten kullandığı DNS
//! sunucusuna aynen iletilir. Sorular hiçbir yere kaydedilmez; yalnızca engellenen site için olay üretilir.

use crate::events::{events_for, now_ms, CheckKind, EngineEvent};
use lru::LruCache;
use std::collections::HashSet;
use std::io;
use std::net::SocketAddr;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{broadcast, Semaphore};
use vigil_core::lexical::analyze_url;
use vigil_core::scoring::{Verdict, VerdictKind};
use vigil_core::Vault;

/// Bekçi görevin "kalkan cevap veriyor mu?" yoklaması için ayrılmış ad.
pub const HEALTH_NAME: &str = "health.vigillocal.invalid";
/// Eşzamanlı dış UDP iletim sınırı: ağ kesintisi/uyku dönüşü port tükenmesini (Tcpip 4266) önler.
pub const MAX_IN_FLIGHT_UDP: usize = 128;
const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(2);
const CACHE_TTL: Duration = Duration::from_secs(600);
/// Yerel ağ ve özel alan adları analiz edilmeden iletilir.
const LOCAL_SUFFIXES: &[&str] = &[".local", ".lan", ".home", ".arpa", ".localhost", ".internal", ".invalid", ".ts.net", ".corp"];

pub type UpstreamFn = Arc<dyn Fn() -> Vec<SocketAddr> + Send + Sync>;

#[derive(Clone)]
pub struct ShieldConfig {
    pub bind: SocketAddr,
    pub upstreams: UpstreamFn,
    pub vault: Arc<Vault>,
    pub events: Option<broadcast::Sender<EngineEvent>>,
    /// Kullanıcının "bu siteye güveniyorum" dediği kayıtlı domainler.
    pub exceptions: Arc<RwLock<HashSet<String>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub id: u16,
    pub name: String,
    pub qtype: u16,
    /// Soru bölümünün paketteki bitişi (başlık + soru).
    pub question_end: usize,
}

#[derive(Debug, Clone)]
pub enum Decision {
    Forward,
    Block(Verdict),
    Health,
}

/// DNS sorusunu çözümler (yalnızca ilk soru; sıkıştırma işaretçisi içeren sorular reddedilir).
pub fn parse_query(packet: &[u8]) -> Option<Query> {
    if packet.len() < 12 || packet[2] & 0x80 != 0 {
        return None;
    }
    let id = u16::from_be_bytes([packet[0], packet[1]]);
    let qdcount = u16::from_be_bytes([packet[4], packet[5]]);
    if qdcount == 0 {
        return None;
    }
    let mut pos = 12;
    let mut labels: Vec<String> = Vec::new();
    loop {
        let len = *packet.get(pos)? as usize;
        pos += 1;
        if len == 0 {
            break;
        }
        if len > 63 || pos + len > packet.len() {
            return None;
        }
        labels.push(String::from_utf8_lossy(&packet[pos..pos + len]).to_ascii_lowercase());
        pos += len;
    }
    let qtype = u16::from_be_bytes([*packet.get(pos)?, *packet.get(pos + 1)?]);
    let question_end = pos + 4;
    if question_end > packet.len() {
        return None;
    }
    Some(Query { id, name: labels.join("."), qtype, question_end })
}

fn response_with_rcode(request: &[u8], rcode: u8) -> Option<Vec<u8>> {
    let q = parse_query(request)?;
    let mut out = Vec::with_capacity(q.question_end);
    out.extend_from_slice(&request[0..2]);
    out.push(0x80 | (request[2] & 0x79)); // QR=1, opcode ve RD korunur, AA/TC=0
    out.push(0x80 | rcode); // RA=1
    out.extend_from_slice(&[0, 1, 0, 0, 0, 0, 0, 0]);
    out.extend_from_slice(&request[12..q.question_end]);
    Some(out)
}

/// "Böyle bir alan adı yok" cevabı.
pub fn nxdomain(request: &[u8]) -> Option<Vec<u8>> {
    response_with_rcode(request, 3)
}

fn servfail(request: &[u8]) -> Option<Vec<u8>> {
    response_with_rcode(request, 2)
}

/// Sağlık yoklamasına dış DNS yanıtlarından (NXDOMAIN) kesin ayrılan sabit 127.0.0.2 A kaydı döner.
pub fn health_answer(request: &[u8]) -> Option<Vec<u8>> {
    let q = parse_query(request)?;
    let mut out = Vec::with_capacity(q.question_end + 16);
    out.extend_from_slice(&request[0..2]);
    out.push(0x80 | (request[2] & 0x79));
    out.push(0x80); // RA=1, RCODE=0 (NOERROR)
    out.extend_from_slice(&[0, 1, 0, 1, 0, 0, 0, 0]); // QD=1, AN=1
    out.extend_from_slice(&request[12..q.question_end]);
    out.extend_from_slice(&[0xC0, 0x0C, 0, 1, 0, 1, 0, 0, 0, 0, 0, 4, 127, 0, 0, 2]);
    Some(out)
}

pub fn decide(name: &str, vault: &Vault, exceptions: &HashSet<String>) -> Decision {
    if name == HEALTH_NAME {
        return Decision::Health;
    }
    if !name.contains('.') || LOCAL_SUFFIXES.iter().any(|s| name.ends_with(s)) {
        return Decision::Forward;
    }
    match analyze_url(&format!("http://{name}/"), vault) {
        Some(v) if v.verdict == VerdictKind::Block && !exceptions.contains(&v.registrable_domain) => Decision::Block(v),
        _ => Decision::Forward,
    }
}

/// Tünelin canlı sayaçları: arayüz "devrede mi?" sorusunu bunlarla cevaplar.
#[derive(Debug, Default)]
pub struct ShieldStats {
    pub queries: AtomicU64,
    pub blocked: AtomicU64,
    pub last_query_ms: AtomicU64,
}

/// Çalışan kalkanın adresi ve sayaçları.
#[derive(Clone)]
pub struct ShieldHandle {
    pub addr: SocketAddr,
    pub stats: Arc<ShieldStats>,
}

struct Shield {
    cfg: ShieldConfig,
    cache: Mutex<LruCache<String, (Instant, Decision)>>,
    stats: Arc<ShieldStats>,
}

impl Shield {
    fn decide_cached(&self, name: &str) -> Decision {
        if let Some((at, d)) = self.cache.lock().unwrap().get(name) {
            if at.elapsed() < CACHE_TTL {
                // Kullanıcı sonradan "güveniyorum" dediyse önbellekteki engel kararı geçersizdir.
                if let Decision::Block(v) = d {
                    if self.cfg.exceptions.read().unwrap().contains(&v.registrable_domain) {
                        return Decision::Forward;
                    }
                }
                return d.clone();
            }
        }
        let exceptions = self.cfg.exceptions.read().unwrap().clone();
        let d = decide(name, &self.cfg.vault, &exceptions);
        self.cache.lock().unwrap().put(name.to_string(), (Instant::now(), d.clone()));
        d
    }

    /// Engellenecekse/yoklamaysa hazır cevabı döner; iletilecekse `None`.
    fn local_answer(&self, packet: &[u8]) -> Option<Vec<u8>> {
        let q = parse_query(packet)?;
        let decision = self.decide_cached(&q.name);
        if !matches!(decision, Decision::Health) {
            self.stats.queries.fetch_add(1, Ordering::Relaxed);
            self.stats.last_query_ms.store(now_ms(), Ordering::Relaxed);
        }
        match decision {
            Decision::Health => health_answer(packet),
            Decision::Block(v) => {
                self.stats.blocked.fetch_add(1, Ordering::Relaxed);
                if let Some(tx) = &self.cfg.events {
                    for ev in events_for(&v, CheckKind::Dns, now_ms()) {
                        let _ = tx.send(ev);
                    }
                }
                nxdomain(packet)
            }
            Decision::Forward => None,
        }
    }

    fn upstreams(&self) -> Vec<SocketAddr> {
        (self.cfg.upstreams)().into_iter().filter(|u| *u != self.cfg.bind).collect()
    }
}

async fn forward_udp(packet: &[u8], upstreams: &[SocketAddr]) -> Option<Vec<u8>> {
    for up in upstreams {
        let local: SocketAddr = if up.is_ipv4() { "0.0.0.0:0".parse().unwrap() } else { "[::]:0".parse().unwrap() };
        let Ok(sock) = UdpSocket::bind(local).await else { continue };
        if sock.send_to(packet, up).await.is_err() {
            continue;
        }
        let mut buf = vec![0u8; 4096];
        if let Ok(Ok((n, _))) = tokio::time::timeout(UPSTREAM_TIMEOUT, sock.recv_from(&mut buf)).await {
            buf.truncate(n);
            return Some(buf);
        }
    }
    None
}

async fn forward_tcp(packet: &[u8], upstreams: &[SocketAddr]) -> Option<Vec<u8>> {
    for up in upstreams {
        let attempt = async {
            let mut s = TcpStream::connect(up).await.ok()?;
            s.write_all(&(packet.len() as u16).to_be_bytes()).await.ok()?;
            s.write_all(packet).await.ok()?;
            let len = s.read_u16().await.ok()? as usize;
            let mut resp = vec![0u8; len];
            s.read_exact(&mut resp).await.ok()?;
            Some(resp)
        };
        if let Ok(Some(resp)) = tokio::time::timeout(UPSTREAM_TIMEOUT, attempt).await {
            return Some(resp);
        }
    }
    None
}

async fn handle_tcp(shield: Arc<Shield>, mut stream: TcpStream) {
    let _ = tokio::time::timeout(Duration::from_secs(5), async {
        let len = stream.read_u16().await.ok()? as usize;
        let mut packet = vec![0u8; len];
        stream.read_exact(&mut packet).await.ok()?;
        let resp = match shield.local_answer(&packet) {
            Some(r) => r,
            None => match forward_tcp(&packet, &shield.upstreams()).await {
                Some(r) => r,
                None => servfail(&packet)?,
            },
        };
        stream.write_all(&(resp.len() as u16).to_be_bytes()).await.ok()?;
        stream.write_all(&resp).await.ok()
    })
    .await;
}

/// Kalkanı başlatır (UDP + TCP aynı adreste). Gerçekte bağlanılan adresi ve sayaçları döner.
pub async fn serve(cfg: ShieldConfig) -> io::Result<ShieldHandle> {
    let udp = Arc::new(UdpSocket::bind(cfg.bind).await?);
    let addr = udp.local_addr()?;
    let tcp = TcpListener::bind(addr).await?;
    let stats = Arc::new(ShieldStats::default());
    let shield = Arc::new(Shield {
        cfg: ShieldConfig { bind: addr, ..cfg },
        cache: Mutex::new(LruCache::new(NonZeroUsize::new(10_000).unwrap())),
        stats: Arc::clone(&stats),
    });

    let (s_udp, sock) = (Arc::clone(&shield), Arc::clone(&udp));
    let udp_limit = Arc::new(Semaphore::new(MAX_IN_FLIGHT_UDP));
    tokio::spawn(async move {
        let mut buf = vec![0u8; 4096];
        loop {
            let Ok((n, from)) = sock.recv_from(&mut buf).await else { continue };
            let packet = buf[..n].to_vec();
            if let Some(answer) = s_udp.local_answer(&packet) {
                let _ = sock.send_to(&answer, from).await;
                continue;
            }
            let Ok(permit) = Arc::clone(&udp_limit).try_acquire_owned() else {
                if let Some(r) = servfail(&packet) {
                    let _ = sock.send_to(&r, from).await;
                }
                continue;
            };
            let (s2, sock2) = (Arc::clone(&s_udp), Arc::clone(&sock));
            tokio::spawn(async move {
                let _permit = permit;
                let resp = match forward_udp(&packet, &s2.upstreams()).await {
                    Some(r) => Some(r),
                    None => servfail(&packet),
                };
                if let Some(r) = resp {
                    let _ = sock2.send_to(&r, from).await;
                }
            });
        }
    });

    let s_tcp = Arc::clone(&shield);
    tokio::spawn(async move {
        loop {
            if let Ok((stream, _)) = tcp.accept().await {
                tokio::spawn(handle_tcp(Arc::clone(&s_tcp), stream));
            }
        }
    });
    Ok(ShieldHandle { addr, stats })
}
