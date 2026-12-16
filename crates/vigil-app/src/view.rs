//! Arayüze giden veri: koruma durumu, kalkanların durumu ve Türkçe gerekçe satırları.

use crate::tunnel::TunnelStatus;
use serde::Serialize;
use vigil_core::reasons::render_reasons;
use vigil_core::scoring::VerdictKind;
use vigil_core::Vault;
use vigil_daemon::events::{now_ms, CheckKind, ThreatEvent};
use vigil_daemon::protection::{Mode, Snapshot};

#[derive(Debug, Clone, Serialize)]
pub struct EventView {
    pub at_ms: u64,
    pub host: String,
    /// "Güveniyorum" için kayıtlı alan adı; dosya ve pano korsanı olaylarında yok.
    pub domain: Option<String>,
    pub verdict: VerdictKind,
    pub kind: CheckKind,
    pub brand: Option<String>,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShieldsView {
    /// Tarayıcı eklentisi son 24 saatte bir şey kontrol ettiyse bağlı sayılır.
    pub browser_connected: bool,
    pub browser_last_ms: u64,
    pub clipboard: bool,
    pub files: bool,
    pub files_dir: Option<String>,
    pub tunnel: TunnelStatus,
    pub trusted_domains: Vec<String>,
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
    pub shields: ShieldsView,
    pub app_version: &'static str,
    pub rules_version: String,
}

pub fn event_view(e: &ThreatEvent, vault: &Vault) -> EventView {
    let domain = match e.kind {
        CheckKind::File | CheckKind::Clipper => None,
        _ => Some(e.registrable_domain.clone()),
    };
    EventView {
        at_ms: e.at_ms,
        host: e.host.clone(),
        domain,
        verdict: e.verdict,
        kind: e.kind,
        brand: e.matched_brand.as_ref().and_then(|id| vault.brand(id)).map(|b| b.name.clone()),
        lines: render_reasons(&e.reasons, &e.host, vault),
    }
}

pub fn status_view(s: &Snapshot, engine_error: Option<String>, vault: &Vault, shields: ShieldsView) -> StatusView {
    StatusView {
        mode: s.mode,
        engine_up: s.engine_up,
        engine_error,
        checked_24h: s.checked_24h,
        blocked_7d: s.blocked_7d,
        recent: s.recent.iter().take(50).map(|e| event_view(e, vault)).collect(),
        active: s.active_threat.as_ref().map(|e| event_view(e, vault)),
        shields,
        app_version: env!("CARGO_PKG_VERSION"),
        rules_version: vault.version.clone(),
    }
}

pub fn browser_connected(last_ms: u64) -> bool {
    last_ms > 0 && now_ms().saturating_sub(last_ms) < 24 * 3_600_000
}
