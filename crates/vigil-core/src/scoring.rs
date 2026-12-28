//! Sinyal ağırlıkları, skor birleştirme ve karar eşikleri (spec §6.3, §6.4).

use crate::allowlist::AllowSource;
use crate::url_parse::ParsedUrl;
use serde::{Deserialize, Serialize};

/// Spec tablolarındaki ağırlıklar. Değişiklik = spec değişikliği.
pub fn weight(code: &str) -> f64 {
    match code {
        "BRAND_LOOKALIKE" => 0.70,
        "BRAND_IMPERSONATION" => 0.55,
        "FAKE_GOV_TR" => 0.60,
        "MIXED_SCRIPT" => 0.45,
        "BRAND_FUZZY" => 0.45,
        "AT_SIGN_IN_URL" => 0.40,
        "IP_HOST" => 0.35,
        "SUSPICIOUS_TLD" => 0.20,
        "EXCESSIVE_SUBDOMAINS" => 0.15,
        "SCAM_KEYWORD" => 0.15,
        "HOSTED_ON_SHARED_PLATFORM" => 0.10,
        "URL_SHORTENER" => 0.10,
        "LONG_HOST" => 0.10,
        "IDN_DOMAIN" => 0.05,
        "INSECURE_FORM" => 0.50,
        "CARD_FORM_ON_UNTRUSTED_DOMAIN" => 0.45,
        "PASSWORD_FORM_WITH_BRAND" => 0.45,
        "TCKN_FORM_ON_UNTRUSTED_DOMAIN" => 0.40,
        "BRAND_CONTENT_MISMATCH" => 0.35,
        "SMS_CODE_FORM_ON_UNTRUSTED_DOMAIN" => 0.35,
        "FORM_ACTION_EXTERNAL" => 0.20,
        "BRAND_PAGE_WITH_FORM" => 0.55,
        "SCAM_PAGE_TEXT" => 0.30,
        "EXFIL_KNOWN_ENDPOINT" => 0.80,
        "EXFIL_SENSITIVE_CROSS_DOMAIN" => 0.75,
        "EXFIL_CROSS_DOMAIN_POST" => 0.35,
        "VISUAL_CLONE_MATCH" => 0.78,
        "VISUAL_CLONE_LIKELY" => 0.45,
        "TLS_NEW_FREE_CERT_7D" => 0.25,
        "TLS_NEW_FREE_CERT_14D" => 0.15,
        "TLS_CERT_INVALID_OR_SELF_SIGNED" => 0.40,
        other => panic!("bilinmeyen sinyal kodu: {other}"),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub code: &'static str,
    pub detail: Option<String>,
    pub weight: f64,
}

impl Signal {
    pub fn new(code: &'static str, detail: Option<String>) -> Signal {
        Signal { code, detail, weight: weight(code) }
    }

    pub fn reason(&self) -> String {
        match &self.detail {
            Some(d) => format!("{}:{}", self.code, d),
            None => self.code.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum VerdictKind {
    Allow,
    Warn,
    Block,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub verdict: VerdictKind,
    pub score: f64,
    pub reasons: Vec<String>,
    pub host: String,
    pub registrable_domain: String,
    pub matched_brand: Option<String>,
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Skor = 1 − Π(1 − w), iki ondalığa yuvarlanmış.
pub fn combine(signals: &[Signal]) -> f64 {
    let keep: f64 = signals.iter().map(|s| 1.0 - s.weight).product();
    round2(1.0 - keep)
}

pub fn decide(score: f64) -> VerdictKind {
    const EPS: f64 = 1e-9;
    if score >= 0.66 - EPS {
        VerdictKind::Block
    } else if score >= 0.31 - EPS {
        VerdictKind::Warn
    } else {
        VerdictKind::Allow
    }
}

/// Aynı kod birden fazla gelirse yalnızca ilki tutulur; gerekçeler ağırlığa göre azalan, eşitse koda göre sıralanır.
pub fn make_verdict(p: &ParsedUrl, signals: Vec<Signal>, matched_brand: Option<String>) -> Verdict {
    let mut uniq: Vec<Signal> = Vec::with_capacity(signals.len());
    for s in signals {
        if !uniq.iter().any(|u| u.code == s.code) {
            uniq.push(s);
        }
    }
    uniq.sort_by(|a, b| b.weight.partial_cmp(&a.weight).unwrap().then(a.code.cmp(b.code)));
    let score = combine(&uniq);
    Verdict {
        verdict: decide(score),
        score,
        reasons: uniq.iter().map(Signal::reason).collect(),
        host: p.host.clone(),
        registrable_domain: p.registrable_domain.clone(),
        matched_brand,
    }
}

pub fn allow_verdict(p: &ParsedUrl, src: AllowSource) -> Verdict {
    Verdict {
        verdict: VerdictKind::Allow,
        score: 0.0,
        reasons: vec![format!("ALLOWLISTED:{}", src.as_str())],
        host: p.host.clone(),
        registrable_domain: p.registrable_domain.clone(),
        matched_brand: None,
    }
}
