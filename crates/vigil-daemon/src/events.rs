//! Motor olayları: masaüstü uygulaması bunları dinleyip pop-up ve kırmızı moda geçer.
//! Gizlilik: olaylarda tam URL (yol, parametre) bulunmaz; yalnızca host ve gerekçeler.

use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};
use vigil_core::scoring::{Verdict, VerdictKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckKind {
    Url,
    Dom,
    /// Herhangi bir uygulamada kopyalanan link (SMS, WhatsApp, e-posta…).
    Clipboard,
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
    /// Bir link/sayfa kontrol edildi (sayaç için).
    Checked { at_ms: u64 },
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
    if kind != CheckKind::Dom {
        out.push(EngineEvent::Checked { at_ms });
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
