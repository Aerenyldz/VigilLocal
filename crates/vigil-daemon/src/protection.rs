//! Koruma durumu: arayüzün güvende (yeşil/mavi), tehdit (kırmızı) veya motor kapalı (gri) görünmesine
//! karar verir. Saf mantık; zaman dışarıdan verilir, hiçbir şey diske yazılmaz.

use crate::events::{CheckKind, EngineEvent, ThreatEvent};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use vigil_core::scoring::VerdictKind;

/// BLOCK sonrası arayüzün kırmızı kaldığı süre.
pub const THREAT_HOLD_MS: u64 = 2 * 60 * 1000;
/// Aynı domain için ikinci pop-up'ın bastırıldığı süre.
pub const POPUP_COOLDOWN_MS: u64 = 60 * 1000;
pub const MAX_RECENT: usize = 50;
const DAY_MS: u64 = 24 * 3_600_000;
const WEEK_MS: u64 = 7 * DAY_MS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Safe,
    Threat,
    EngineDown,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub mode: Mode,
    pub engine_up: bool,
    pub checked_24h: usize,
    pub blocked_7d: usize,
    /// En yeni önce.
    pub recent: Vec<ThreatEvent>,
    /// Kırmızı moddaysa tetikleyen olay.
    pub active_threat: Option<ThreatEvent>,
    /// Tarayıcı eklentisinin son kontrol zamanı (0 = hiç). Arayüz "eklenti bağlı mı?" der.
    pub browser_last_ms: u64,
}

#[derive(Debug, Default)]
pub struct Protection {
    engine_up: bool,
    checks: VecDeque<u64>,
    blocks: VecDeque<u64>,
    recent: VecDeque<ThreatEvent>,
    threat_until_ms: u64,
    active_threat: Option<ThreatEvent>,
    last_popup: HashMap<String, u64>,
    browser_last_ms: u64,
}

impl Protection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_engine_up(&mut self, up: bool) {
        self.engine_up = up;
    }

    /// Kullanıcı "Tamam" dedi: kırmızı mod hemen biter.
    pub fn acknowledge(&mut self) {
        self.threat_until_ms = 0;
        self.active_threat = None;
    }

    /// Olayı işler; pop-up gösterilmesi gerekiyorsa o olayı döner.
    pub fn on_event(&mut self, ev: &EngineEvent, now_ms: u64) -> Option<ThreatEvent> {
        match ev {
            EngineEvent::Checked { at_ms, kind } => {
                if *kind == CheckKind::Url {
                    self.browser_last_ms = self.browser_last_ms.max(*at_ms);
                }
                self.checks.push_back(*at_ms);
                self.prune(now_ms);
                None
            }
            EngineEvent::Threat(t) => {
                // Aynı ziyaretin tekrarı (çift kontrol, sayfa yeniden taraması) tek olaydır:
                // listeye ve sayaca yeniden girmez, yalnızca kırmızı modu tazeler.
                let repeat = self.recent.iter().any(|r| {
                    r.registrable_domain == t.registrable_domain
                        && r.verdict == t.verdict
                        && t.at_ms.abs_diff(r.at_ms) < POPUP_COOLDOWN_MS
                });
                if repeat {
                    if t.verdict == VerdictKind::Block {
                        self.threat_until_ms = now_ms + THREAT_HOLD_MS;
                        self.active_threat = Some(t.clone());
                    }
                    return None;
                }
                self.recent.push_front(t.clone());
                self.recent.truncate(MAX_RECENT);
                if t.verdict != VerdictKind::Block {
                    return None;
                }
                self.blocks.push_back(t.at_ms);
                self.threat_until_ms = now_ms + THREAT_HOLD_MS;
                self.active_threat = Some(t.clone());
                self.prune(now_ms);
                let last = self.last_popup.get(&t.registrable_domain).copied();
                if last.is_some_and(|l| now_ms.saturating_sub(l) < POPUP_COOLDOWN_MS) {
                    return None;
                }
                self.last_popup.insert(t.registrable_domain.clone(), now_ms);
                Some(t.clone())
            }
        }
    }

    fn prune(&mut self, now_ms: u64) {
        while self.checks.front().is_some_and(|t| now_ms.saturating_sub(*t) > DAY_MS) {
            self.checks.pop_front();
        }
        while self.blocks.front().is_some_and(|t| now_ms.saturating_sub(*t) > WEEK_MS) {
            self.blocks.pop_front();
        }
        self.last_popup.retain(|_, t| now_ms.saturating_sub(*t) < POPUP_COOLDOWN_MS);
    }

    pub fn snapshot(&self, now_ms: u64) -> Snapshot {
        let in_threat = now_ms < self.threat_until_ms;
        let mode = if !self.engine_up {
            Mode::EngineDown
        } else if in_threat {
            Mode::Threat
        } else {
            Mode::Safe
        };
        Snapshot {
            mode,
            engine_up: self.engine_up,
            checked_24h: self.checks.iter().filter(|t| now_ms.saturating_sub(**t) <= DAY_MS).count(),
            blocked_7d: self.blocks.iter().filter(|t| now_ms.saturating_sub(**t) <= WEEK_MS).count(),
            recent: self.recent.iter().cloned().collect(),
            active_threat: if in_threat { self.active_threat.clone() } else { None },
            browser_last_ms: self.browser_last_ms,
        }
    }
}
