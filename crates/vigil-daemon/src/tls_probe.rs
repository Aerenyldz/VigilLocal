//! Yerel, SSRF korumalı TLS sertifika inceleyicisi.
//! - Harici WHOIS / CT / bulut servisi YOK; yalnızca tarayıcının zaten açtığı hedef host'un 443 portuna
//!   yalın TLS el sıkışması yapılır, HTTP/çerez/yol gönderilmeden `notBefore`, `issuer` ve doğrulama durumu okunur.
//! - Özel/yerel IP'ler (SSRF) kesinlikle reddedilir.
//! - Ham sertifika bellekte işlem biter bitmez bırakılır; yalnızca özet `TlsSignals` RAM önbellekte tutulur.

use crate::cache::TtlCache;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, Error as RustlsError, RootCertStore, SignatureScheme};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::net::{lookup_host, TcpStream};
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use vigil_core::tls_rules::{is_free_dv_issuer, TlsSignals};
use x509_parser::parse_x509_certificate;

const PROBE_TIMEOUT: Duration = Duration::from_millis(1200);
const CACHE_CAP: usize = 2000;
const CACHE_TTL: Duration = Duration::from_secs(6 * 3600);
const MAX_CONCURRENT_PROBES: usize = 4;

fn ipv4_is_forbidden(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    let is_cgnat = o[0] == 100 && (64..=127).contains(&o[1]);
    let is_doc = (o[0] == 192 && o[1] == 0 && o[2] == 2)
        || (o[0] == 198 && o[1] == 51 && o[2] == 100)
        || (o[0] == 203 && o[1] == 0 && o[2] == 113);
    let is_bench = o[0] == 198 && (o[1] == 18 || o[1] == 19);
    let is_reserved = o[0] >= 240;
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_broadcast()
        || is_cgnat
        || is_doc
        || is_bench
        || is_reserved
}

fn ipv6_is_forbidden(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return ipv4_is_forbidden(v4);
    }
    let seg0 = ip.segments()[0];
    let is_ula = (seg0 & 0xfe00) == 0xfc00;
    let is_ll = (seg0 & 0xffc0) == 0xfe80;
    let is_doc = ip.segments()[0] == 0x2001 && ip.segments()[1] == 0x0db8;
    ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || is_ula || is_ll || is_doc
}

/// SSRF koruması: yerel, özel ağ, CGNAT, link-local, multicast, doc ve IPv4-mapped IPv6 adresleri yasak.
pub fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => ipv4_is_forbidden(v4),
        IpAddr::V6(v6) => ipv6_is_forbidden(v6),
    }
}

fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Saf X.509 DER ayrıştırıcı (testlerde ağsız doğrudan çağrılır).
pub fn parse_cert_der(der: &[u8], now_secs: i64, webpki_verified: bool) -> Option<TlsSignals> {
    let (_, cert) = parse_x509_certificate(der).ok()?;
    let nb = cert.validity().not_before.timestamp();
    let na = cert.validity().not_after.timestamp();
    let expired_or_future = now_secs < nb || now_secs > na;
    let age_days = if now_secs >= nb {
        Some(((now_secs - nb) / 86_400).min(u32::MAX as i64) as u32)
    } else {
        Some(0)
    };
    let issuer_dn = cert.issuer().to_string();
    let free_label = is_free_dv_issuer(&issuer_dn);
    Some(TlsSignals {
        cert_age_days: age_days,
        is_free_dv_ca: free_label.is_some(),
        issuer_name: free_label.map(str::to_string),
        cert_invalid_or_self_signed: !webpki_verified || expired_or_future,
    })
}

#[derive(Debug)]
struct LeafCaptureVerifier {
    inner: Arc<dyn ServerCertVerifier>,
    leaf_der: Arc<Mutex<Option<Vec<u8>>>>,
    verified: Arc<Mutex<bool>>,
}

impl ServerCertVerifier for LeafCaptureVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, RustlsError> {
        *self.leaf_der.lock().unwrap() = Some(end_entity.as_ref().to_vec());
        let res = self.inner.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now);
        *self.verified.lock().unwrap() = res.is_ok();
        // El sıkışmasını bilerek kesmeyiz ki self-signed/süresi dolmuş sertifikayı da okuyup işaretleyebilelim.
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

fn build_verifier(
    leaf_der: Arc<Mutex<Option<Vec<u8>>>>,
    verified: Arc<Mutex<bool>>,
) -> Option<ClientConfig> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let inner = rustls::client::WebPkiServerVerifier::builder_with_provider(Arc::new(roots), Arc::clone(&provider))
        .build()
        .ok()?;
    let verifier = Arc::new(LeafCaptureVerifier { inner, leaf_der, verified });
    let cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .ok()?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    Some(cfg)
}

/// Hedef host'un 443 portuna yalın TLS el sıkışması yapıp sertifika meta verisini döndürür.
pub async fn probe_host(host: &str, dur: Duration) -> Option<TlsSignals> {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host == "localhost" || host.parse::<IpAddr>().is_ok() {
        return None;
    }
    let server_name = ServerName::try_from(host.clone()).ok()?;

    let addrs: Vec<SocketAddr> = timeout(dur, lookup_host((host.as_str(), 443u16))).await.ok()?.ok()?.collect();
    let target = addrs.into_iter().next()?;
    // SSRF koruması: yasak IP'ye asla bağlanılmaz.
    if is_forbidden_ip(target.ip()) {
        return None;
    }

    let leaf_der = Arc::new(Mutex::new(None::<Vec<u8>>));
    let verified = Arc::new(Mutex::new(false));
    let cfg = build_verifier(Arc::clone(&leaf_der), Arc::clone(&verified))?;
    let connector = TlsConnector::from(Arc::new(cfg));

    let res = timeout(dur, async {
        let tcp = TcpStream::connect(target).await.ok()?;
        let _tls = connector.connect(server_name, tcp).await.ok()?;
        // El sıkışması bittiği an bağlantı kapanır — HTTP/çerez/path gönderilmez.
        Some(())
    })
    .await;

    let mut der_opt = leaf_der.lock().unwrap().take();
    let is_verified = *verified.lock().unwrap();
    if res.is_err() && der_opt.is_none() {
        return None;
    }
    let parsed = der_opt.as_deref().and_then(|der| parse_cert_der(der, now_unix(), is_verified));
    // Ham sertifika baytlarını bellekten düşürmeden önce sıfırla.
    if let Some(ref mut buf) = der_opt {
        buf.fill(0);
    }
    parsed
}

pub struct TlsProbeService {
    cache: TtlCache<Option<TlsSignals>>,
    sem: Arc<Semaphore>,
}

impl Default for TlsProbeService {
    fn default() -> Self {
        Self::new()
    }
}

impl TlsProbeService {
    pub fn new() -> Self {
        Self {
            cache: TtlCache::new(CACHE_CAP, CACHE_TTL),
            sem: Arc::new(Semaphore::new(MAX_CONCURRENT_PROBES)),
        }
    }

    /// Yalnızca önbellekte varsa döndürür (0 ms ağ beklemesi).
    pub fn get_cached(&self, host: &str) -> Option<TlsSignals> {
        let key = host.trim().trim_end_matches('.').to_ascii_lowercase();
        self.cache.get(&key).flatten()
    }

    /// Önbellekten okur veya eşzamanlılık sınırı (4) içinde yerel TLS el sıkışması yapar.
    pub async fn inspect(&self, host: &str) -> Option<TlsSignals> {
        let key = host.trim().trim_end_matches('.').to_ascii_lowercase();
        if let Some(hit) = self.cache.get(&key) {
            return hit;
        }
        let _permit = match self.sem.try_acquire() {
            Ok(p) => p,
            Err(_) => return None,
        };
        let result = probe_host(&key, PROBE_TIMEOUT).await;
        self.cache.insert(key, result.clone());
        result
    }
}
