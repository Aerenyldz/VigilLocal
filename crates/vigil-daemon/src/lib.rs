//! VigilLocal yerel servisi. Yalnızca 127.0.0.1'de, yalnızca tarayıcı eklentisine hizmet eder.

pub mod cache;
pub mod config;
pub mod guard;
pub mod routes;

use axum::middleware::from_fn_with_state;
use axum::routing::{get, post};
use axum::Router;
use cache::TtlCache;
use config::{Settings, MAX_BODY_BYTES};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tower_http::limit::RequestBodyLimitLayer;
use vigil_core::scoring::Verdict;
use vigil_core::Vault;

#[derive(Clone)]
pub struct AppState {
    pub settings: Arc<Settings>,
    pub vault: Arc<Vault>,
    pub cache: Arc<TtlCache<Verdict>>,
}

pub fn build_app(settings: Settings, vault: Arc<Vault>) -> Router {
    let state = AppState {
        settings: Arc::new(settings),
        vault,
        cache: Arc::new(TtlCache::new(5000, Duration::from_secs(600))),
    };
    let v1 = Router::new()
        .route("/v1/check/url", post(routes::check_url))
        .route("/v1/check/dom", post(routes::check_dom))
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
