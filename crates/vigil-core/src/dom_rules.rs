//! Sayfa (DOM) sinyal kuralları (spec §6.4). Yalnızca evet/hayır bayrakları ve marka id'leri; alan değeri asla.

use crate::allowlist::match_allowlist;
use crate::lexical::url_signals;
use crate::scoring::{allow_verdict, make_verdict, Signal, Verdict};
use crate::tls_rules::{tls_signals, TlsSignals};
use crate::url_parse::{parse_url, ParsedUrl};
use crate::vault::Vault;
use crate::visual::{match_visual, parse_dhash_hex};
use serde::{Deserialize, Serialize};

pub const MAX_BRAND_HITS: usize = 20;
pub const MAX_BRAND_HIT_LEN: usize = 40;
pub const MAX_SCAM_PHRASES: usize = 10;
pub const MAX_EXFIL_LABEL_LEN: usize = 120;
/// Sayfa başlığı ve başlıklarında aranan tuzak ifadelerin kimlikleri (eklenti bunları gönderir; başka kimlik yok sayılır).
pub const SCAM_PHRASES: &[&str] = &[
    "ceza", "borc", "odeme", "iade", "tebligat", "icra", "son-gun", "askiya", "dogrula", "kargo-ucreti", "gumruk",
    "kazandiniz", "hediye", "aidat",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomSignals {
    pub has_card_field: bool,
    pub has_cvv_field: bool,
    pub has_expiry_field: bool,
    pub has_tckn_field: bool,
    pub has_sms_code_field: bool,
    pub has_password_field: bool,
    pub form_action_external: bool,
    pub is_https: bool,
    #[serde(default)]
    pub brand_hits: Vec<String>,
    /// Sayfada bilgi girilen herhangi bir alan var mı (plaka, telefon, ad…). Değeri asla gönderilmez.
    #[serde(default)]
    pub has_text_input: bool,
    /// Başlıklarda geçen tuzak ifadelerin kimlikleri (`SCAM_PHRASES`).
    #[serde(default)]
    pub scam_phrases: Vec<String>,
    /// Bilinen veri sızdırma uç noktası etiketi (host/alan adı; değer veya sorgu yok).
    #[serde(default)]
    pub exfil_known_endpoint: Option<String>,
    /// Güvenilmeyen farklı alan adına giden form/istek hedefi (yalnızca kayıtlı alan adı).
    #[serde(default)]
    pub exfil_cross_domain_target: Option<String>,
    /// Giden istekte bellek içi hassas veri deseni tespit edildi mi? (Değer asla gönderilmez.)
    #[serde(default)]
    pub exfil_sensitive_payload: bool,
    /// RAM içinde hesaplanmış 128-bit dual dHash (32 hex karakter; görsel asla gönderilmez).
    #[serde(default)]
    pub visual_dhash: Option<String>,
}

impl DomSignals {
    pub fn validate(&self) -> Result<(), String> {
        if self.brand_hits.len() > MAX_BRAND_HITS {
            return Err(format!("brand_hits en fazla {MAX_BRAND_HITS} öğe olabilir"));
        }
        if self.brand_hits.iter().any(|b| b.chars().count() > MAX_BRAND_HIT_LEN) {
            return Err(format!("brand_hits öğeleri en fazla {MAX_BRAND_HIT_LEN} karakter olabilir"));
        }
        if self.scam_phrases.len() > MAX_SCAM_PHRASES || self.scam_phrases.iter().any(|p| p.len() > 30) {
            return Err(format!("scam_phrases en fazla {MAX_SCAM_PHRASES} kısa kimlik olabilir"));
        }
        if self.exfil_known_endpoint.as_ref().is_some_and(|x| x.chars().count() > MAX_EXFIL_LABEL_LEN) {
            return Err(format!("exfil_known_endpoint en fazla {MAX_EXFIL_LABEL_LEN} karakter olabilir"));
        }
        if self.exfil_cross_domain_target.as_ref().is_some_and(|x| x.chars().count() > MAX_EXFIL_LABEL_LEN) {
            return Err(format!("exfil_cross_domain_target en fazla {MAX_EXFIL_LABEL_LEN} karakter olabilir"));
        }
        if self.visual_dhash.as_deref().is_some_and(|h| parse_dhash_hex(h).is_none()) {
            return Err("visual_dhash tam 32 hex karakter olmalıdır".to_string());
        }
        Ok(())
    }

    fn any_sensitive(&self) -> bool {
        self.has_card_field
            || self.has_cvv_field
            || self.has_expiry_field
            || self.has_tckn_field
            || self.has_sms_code_field
            || self.has_password_field
    }
}

/// Bilinmeyen marka id'leri ve sayfanın kendi resmi markası atılır.
fn relevant_brands<'a>(p: &ParsedUrl, s: &'a DomSignals, v: &Vault) -> Vec<&'a str> {
    s.brand_hits
        .iter()
        .filter(|id| {
            v.brand(id)
                .map(|b| !b.official_domains.contains(&p.registrable_domain))
                .unwrap_or(false)
        })
        .map(String::as_str)
        .collect()
}

pub fn dom_signals(p: &ParsedUrl, s: &DomSignals, v: &Vault) -> Vec<Signal> {
    let mut out = Vec::new();
    let brands = relevant_brands(p, s, v);
    let first_brand = brands.first().map(|b| b.to_string());
    let phrase = s.scam_phrases.iter().find(|x| SCAM_PHRASES.contains(&x.as_str())).cloned();
    let has_form = s.has_text_input || s.any_sensitive();
    // Sahte kurum sayfası: resmi bir kurum gibi görünüp (başlıkta İSPARK, e-Devlet, banka…) bilgi isteyen form.
    // İlk adımda yalnızca plaka/telefon istense bile yakalanır; kart alanı genelde bir sonraki adımda gelir.
    if has_form {
        if let Some(b) = &first_brand {
            out.push(Signal::new("BRAND_PAGE_WITH_FORM", Some(b.clone())));
        }
        if let Some(ph) = phrase.filter(|_| first_brand.is_some() || s.any_sensitive()) {
            out.push(Signal::new("SCAM_PAGE_TEXT", Some(ph)));
        }
    }
    if let Some(ep) = &s.exfil_known_endpoint {
        if has_form || s.exfil_sensitive_payload {
            out.push(Signal::new("EXFIL_KNOWN_ENDPOINT", Some(ep.clone())));
        }
    } else if let Some(tgt) = &s.exfil_cross_domain_target {
        if s.exfil_sensitive_payload {
            out.push(Signal::new("EXFIL_SENSITIVE_CROSS_DOMAIN", Some(tgt.clone())));
        } else if s.any_sensitive() {
            out.push(Signal::new("EXFIL_CROSS_DOMAIN_POST", Some(tgt.clone())));
        }
    }
    if let Some(hash) = &s.visual_dhash {
        if let Some(m) = match_visual(p, hash, v) {
            let code = if m.is_critical { "VISUAL_CLONE_MATCH" } else { "VISUAL_CLONE_LIKELY" };
            out.push(Signal::new(code, Some(m.brand_id)));
        }
    }
    if !s.any_sensitive() {
        return out;
    }
    if !s.is_https {
        out.push(Signal::new("INSECURE_FORM", None));
    }
    if s.has_card_field || s.has_cvv_field || s.has_expiry_field {
        out.push(Signal::new("CARD_FORM_ON_UNTRUSTED_DOMAIN", None));
    }
    if s.has_password_field {
        if let Some(b) = &first_brand {
            out.push(Signal::new("PASSWORD_FORM_WITH_BRAND", Some(b.clone())));
        }
    }
    if s.has_tckn_field {
        out.push(Signal::new("TCKN_FORM_ON_UNTRUSTED_DOMAIN", None));
    }
    if let Some(b) = &first_brand {
        out.push(Signal::new("BRAND_CONTENT_MISMATCH", Some(b.clone())));
    }
    if s.has_sms_code_field {
        out.push(Signal::new("SMS_CODE_FORM_ON_UNTRUSTED_DOMAIN", None));
    }
    if s.form_action_external {
        out.push(Signal::new("FORM_ACTION_EXTERNAL", None));
    }
    out
}

/// URL ve sayfa sinyallerini tek kararda birleştirir. Allowlist'teki domainlerde DOM skorlanmaz.
pub fn analyze_dom(url: &str, s: &DomSignals, v: &Vault) -> Option<Verdict> {
    analyze_dom_with_tls(url, s, None, v)
}

/// URL, sayfa (DOM) ve (varsa) yerel TLS sertifika meta verisini tek kararda birleştirir.
pub fn analyze_dom_with_tls(url: &str, s: &DomSignals, tls: Option<&TlsSignals>, v: &Vault) -> Option<Verdict> {
    let p = parse_url(url)?;
    // Yerel geliştirme sunucuları ve modem/router arayüzleri sayfa içeriğine göre puanlanmaz (spec §6.3 m.3).
    if p.is_local {
        return Some(make_verdict(&p, vec![], None));
    }
    if let Some(src) = match_allowlist(&p, v) {
        return Some(allow_verdict(&p, src));
    }
    let (mut signals, brand) = url_signals(&p, v);
    let has_url_signal = !signals.is_empty();
    let rel_brands = relevant_brands(&p, s, v);
    let has_scam_phrase = s.scam_phrases.iter().any(|x| SCAM_PHRASES.contains(&x.as_str()));
    let has_risk_context = s.any_sensitive()
        || (s.has_text_input && (!rel_brands.is_empty() || has_scam_phrase))
        || has_url_signal;
    signals.extend(dom_signals(&p, s, v));
    if let Some(t) = tls {
        signals.extend(tls_signals(t, has_risk_context));
    }
    Some(make_verdict(&p, signals, brand))
}
