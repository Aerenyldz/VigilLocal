//! Arayüze giden veri: koruma durumu + Türkçe gerekçe satırları.

use serde::Serialize;
use vigil_core::reasons::render_reasons;
use vigil_core::scoring::VerdictKind;
use vigil_core::Vault;
use vigil_daemon::events::{CheckKind, ThreatEvent};
use vigil_daemon::protection::{Mode, Snapshot};

#[derive(Debug, Clone, Serialize)]
pub struct EventView {
    pub at_ms: u64,
    pub host: String,
    pub verdict: VerdictKind,
    pub kind: CheckKind,
    pub brand: Option<String>,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusView {
    pub mode: Mode,
    pub engine_up: bool,
    pub engine_error: Option<String>,
    pub checked_24h: usize,
    pub blocked_7d: usize,
    pub recent: Vec<EventView>,
    pub active: Option<EventView>,
}

pub fn event_view(e: &ThreatEvent, vault: &Vault) -> EventView {
    EventView {
        at_ms: e.at_ms,
        host: e.host.clone(),
        verdict: e.verdict,
        kind: e.kind,
        brand: e.matched_brand.as_ref().and_then(|id| vault.brand(id)).map(|b| b.name.clone()),
        lines: render_reasons(&e.reasons, &e.host, vault),
    }
}

pub fn status_view(s: &Snapshot, engine_error: Option<String>, vault: &Vault) -> StatusView {
    StatusView {
        mode: s.mode,
        engine_up: s.engine_up,
        engine_error,
        checked_24h: s.checked_24h,
        blocked_7d: s.blocked_7d,
        recent: s.recent.iter().take(20).map(|e| event_view(e, vault)).collect(),
        active: s.active_threat.as_ref().map(|e| event_view(e, vault)),
    }
}
