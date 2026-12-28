//! Saf TLS sertifika heuristik kuralları (harici WHOIS yok, ağ yok, dosya yok).
//! Ağ üzerinden `notBefore` ve `issuer` okuma işi yalnızca `vigil-daemon::tls_probe` katmanındadır.

use crate::scoring::Signal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TlsSignals {
    /// Sertifika yaşı (gün). None = okunamadı.
    pub cert_age_days: Option<u32>,
    /// Ücretsiz/otomatik DV yayıncı mı (Let's Encrypt, ZeroSSL, Google Trust Services, Buypass, Cloudflare)?
    pub is_free_dv_ca: bool,
    /// Kısa yayıncı etiketi (log/UI için, ör. "Let's Encrypt").
    pub issuer_name: Option<String>,
    /// Self-signed, süresi dolmuş veya host/SAN uyuşmazlığı.
    pub cert_invalid_or_self_signed: bool,
}

/// X.509 Issuer DN metninden ücretsiz/otomatik DV yayıncıyı tanır.
pub fn is_free_dv_issuer(issuer_dn: &str) -> Option<&'static str> {
    let s = issuer_dn.to_ascii_lowercase();
    if s.contains("let's encrypt")
        || s.contains("letsencrypt")
        || (s.contains("isrg") && (s.contains("r3") || s.contains("r10") || s.contains("r11") || s.contains("e5") || s.contains("e6")))
    {
        return Some("Let's Encrypt");
    }
    if s.contains("zerossl") {
        return Some("ZeroSSL");
    }
    if s.contains("google trust services")
        || s.contains("gts ca")
        || (s.contains("we1") && s.contains("google"))
    {
        return Some("Google Trust Services");
    }
    if s.contains("buypass") {
        return Some("Buypass");
    }
    if s.contains("cloudflare") {
        return Some("Cloudflare");
    }
    if s.contains("cpanel") {
        return Some("cPanel AutoSSL");
    }
    None
}

/// Yanlış pozitif koruması: Yeni ücretsiz DV sertifikası TEK BAŞINA WARN bile üretmez;
/// yalnızca `has_risk_context` (hassas form, marka eşleşmesi, tuzak ifade veya URL sinyali) varken ağırlık ekler.
pub fn tls_signals(tls: &TlsSignals, has_risk_context: bool) -> Vec<Signal> {
    let mut out = Vec::new();
    if tls.cert_invalid_or_self_signed {
        out.push(Signal::new("TLS_CERT_INVALID_OR_SELF_SIGNED", None));
    }
    if has_risk_context && tls.is_free_dv_ca {
        if let Some(days) = tls.cert_age_days {
            if days <= 7 {
                out.push(Signal::new("TLS_NEW_FREE_CERT_7D", Some(format!("{days} gün"))));
            } else if days <= 14 {
                out.push(Signal::new("TLS_NEW_FREE_CERT_14D", Some(format!("{days} gün"))));
            }
        }
    }
    out
}
