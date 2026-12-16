//! Pano kalkanı: kopyalanan metindeki linkleri analiz eder. Metnin kendisi hiçbir yere yazılmaz,
//! olaylarda yalnızca linkin host'u ve gerekçeler bulunur.

use crate::events::{events_for, CheckKind, EngineEvent};
use vigil_core::extract::extract_links;
use vigil_core::lexical::analyze_url;
use vigil_core::Vault;

pub fn scan_text(text: &str, vault: &Vault, at_ms: u64) -> Vec<EngineEvent> {
    extract_links(text)
        .iter()
        .filter_map(|link| analyze_url(link, vault))
        .flat_map(|v| events_for(&v, CheckKind::Clipboard, at_ms))
        .collect()
}
