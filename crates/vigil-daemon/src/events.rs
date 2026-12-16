//! Motor olayları: masaüstü uygulaması bunları dinleyip pop-up ve kırmızı moda geçer.
//! Gizlilik: olaylarda tam URL (yol, parametre) bulunmaz; yalnızca host ve gerekçeler.

use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};
use vigil_core::files::FileRisk;
use vigil_core::payment::{mask, ClipperAlert};
use vigil_core::scoring::{Verdict, VerdictKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckKind {
    Url,
    Dom,
    /// Herhangi bir uygulamada kopyalanan link (SMS, WhatsApp, e-posta…).
    Clipboard,
    /// Panodaki IBAN / kripto adresinin fark ettirmeden değiştirilmesi.
    Clipper,
    /// İndirilenler klasörüne gelen tehlikeli dosya.
    File,
    /// Kalkan tüneli: bir programın sahte bir siteye bağlanma isteği.
    Dns,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThreatEvent {
    pub at_ms: u64,
    pub host: String,
    pub registrable_domain: String,
    pub verdict: VerdictKind,
    pub score: f64,
    pub reasons: Vec<String>,
    pub matched_brand: Option<String>,
    pub kind: CheckKind,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineEvent {
    /// Bir link kontrol edildi (sayaç ve "tarayıcı eklentisi bağlı mı" bilgisi için).
    Checked { at_ms: u64, kind: CheckKind },
    /// WARN veya BLOCK kararı.
    Threat(ThreatEvent),
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Bir karar için yayınlanacak olaylar: link kontrolünde (tarayıcı veya pano) `Checked` (sayaç), WARN/BLOCK ise ayrıca `Threat`.
/// Sayfa (DOM) analizleri link sayılmaz.
pub fn events_for(v: &Verdict, kind: CheckKind, at_ms: u64) -> Vec<EngineEvent> {
    let mut out = Vec::new();
    if matches!(kind, CheckKind::Url | CheckKind::Clipboard) {
        out.push(EngineEvent::Checked { at_ms, kind });
    }
    if v.verdict != VerdictKind::Allow {
        out.push(EngineEvent::Threat(ThreatEvent {
            at_ms,
            host: v.host.clone(),
            registrable_domain: v.registrable_domain.clone(),
            verdict: v.verdict,
            score: v.score,
            reasons: v.reasons.clone(),
            matched_brand: v.matched_brand.clone(),
            kind,
        }));
    }
    out
}

/// İndirilenler klasöründeki riskli dosya için olay (yalnızca dosya adı; içerik yok).
pub fn file_event(name: &str, risk: &FileRisk, at_ms: u64) -> EngineEvent {
    EngineEvent::Threat(ThreatEvent {
        at_ms,
        host: name.to_string(),
        registrable_domain: format!("dosya:{name}"),
        verdict: risk.verdict,
        score: if risk.verdict == VerdictKind::Block { 1.0 } else { 0.5 },
        reasons: risk.reasons.clone(),
        matched_brand: None,
        kind: CheckKind::File,
    })
}

/// Pano korsanı alarmı. Numaraların ortası gizlenir; tam IBAN/adres olaya yazılmaz.
pub fn clipper_event(alert: &ClipperAlert, at_ms: u64) -> EngineEvent {
    EngineEvent::Threat(ThreatEvent {
        at_ms,
        host: format!("{} → {}", mask(&alert.before), mask(&alert.after)),
        registrable_domain: "pano-korsani".into(),
        verdict: VerdictKind::Block,
        score: 1.0,
        reasons: vec![format!("CLIPBOARD_SWAP:{}", alert.kind.label())],
        matched_brand: None,
        kind: CheckKind::Clipper,
    })
}
