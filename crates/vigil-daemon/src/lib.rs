//! VigilLocal yerel servisi. Yalnızca 127.0.0.1'de, yalnızca tarayıcı eklentisine hizmet eder.

pub mod cache;
pub mod clipboard;
pub mod config;
pub mod events;
pub mod guard;
pub mod protection;
pub mod routes;
pub mod tls_probe;

use axum::middleware::from_fn_with_state;
use axum::routing::{get, post};
use axum::Router;
use cache::TtlCache;
use config::{Settings, MAX_BODY_BYTES};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;
use tower_http::limit::RequestBodyLimitLayer;
use vigil_core::scoring::Verdict;
use vigil_core::Vault;

#[derive(Clone)]
pub struct AppState {
    pub settings: Arc<Settings>,
    pub vault: Arc<Vault>,
    pub cache: Arc<TtlCache<Verdict>>,
    pub tls: Arc<tls_probe::TlsProbeService>,
    /// Masaüstü uygulaması dinliyorsa olay kanalı.
    pub events: Option<broadcast::Sender<events::EngineEvent>>,
}

pub fn build_app(settings: Settings, vault: Arc<Vault>) -> Router {
    build_app_with_events(settings, vault, None)
}

/// Olay yayınlayan sürüm: her kontrol `Checked`, her WARN/BLOCK ayrıca `Threat` olayı üretir.
pub fn build_app_with_events(
    settings: Settings,
    vault: Arc<Vault>,
    events: Option<broadcast::Sender<events::EngineEvent>>,
) -> Router {
    let state = AppState {
        settings: Arc::new(settings),
        vault,
        cache: Arc::new(TtlCache::new(5000, Duration::from_secs(600))),
        tls: Arc::new(tls_probe::TlsProbeService::new()),
        events,
    };
    let v1 = Router::new()
        .route("/v1/check/url", post(routes::check_url))
        .route("/v1/check/dom", post(routes::check_dom))
        .route("/v1/check/exfil", post(routes::check_exfil))
        .route("/v1/check/tls", post(routes::check_tls))
        .layer(from_fn_with_state(state.clone(), guard::origin_guard));
    Router::new()
        .route("/health", get(routes::health))
        .merge(v1)
        .layer(RequestBodyLimitLayer::new(MAX_BODY_BYTES))
        .layer(from_fn_with_state(state.clone(), guard::host_guard))
        .with_state(state)
}

/// Tranco listesi (satır başına bir domain). Dosya yoksa boş küme.
pub fn load_tranco(path: &Path) -> HashSet<String> {
    std::fs::read_to_string(path)
        .map(|s| s.lines().map(|l| l.trim().to_ascii_lowercase()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

pub const TRANCO_FILE: &str = "tranco_top100k.txt";

/// Tranco listesinin yeri: yalnızca MUTLAK bir `VIGIL_TRANCO_PATH` ya da uygulamanın kendi veri klasörü.
/// Çalışma klasörüne göre göreli yol ASLA kullanılmaz: başlatıldığı klasöre bırakılan sahte bir liste
/// oltalama sitelerini "güvenilir" yapabilirdi.
pub fn resolve_tranco_path(env: Option<String>, data_dir: Option<&Path>) -> Option<std::path::PathBuf> {
    if let Some(p) = env.map(std::path::PathBuf::from).filter(|p| p.is_absolute()) {
        return Some(p);
    }
    data_dir.map(|d| d.join(TRANCO_FILE))
}
pub mod dnsshield;
