//! Pano kalkanı: kopyalanan metindeki linkleri analiz eder. Metnin kendisi hiçbir yere yazılmaz,
//! olaylarda yalnızca linkin host'u ve gerekçeler bulunur.

use crate::events::{clipper_event, events_for, CheckKind, EngineEvent};
use vigil_core::extract::extract_links;
use vigil_core::payment::ClipperGuard;
use vigil_core::lexical::analyze_url;
use vigil_core::Vault;

pub fn scan_text(text: &str, vault: &Vault, at_ms: u64) -> Vec<EngineEvent> {
    extract_links(text)
        .iter()
        .filter_map(|link| analyze_url(link, vault))
        .flat_map(|v| events_for(&v, CheckKind::Clipboard, at_ms))
        .collect()
}

/// Pano değiştiğinde çağrılır: önce pano korsanı kontrolü, sonra metindeki linklerin analizi.
#[derive(Debug, Default)]
pub struct ClipboardShield {
    guard: ClipperGuard,
}

impl ClipboardShield {
    pub fn on_change(&mut self, text: &str, vault: &Vault, at_ms: u64) -> Vec<EngineEvent> {
        let mut out = Vec::new();
        if let Some(alert) = self.guard.observe(text, at_ms) {
            out.push(clipper_event(&alert, at_ms));
        }
        out.extend(scan_text(text, vault, at_ms));
        out
    }
}
