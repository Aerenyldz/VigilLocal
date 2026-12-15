//! HTTP uçları (docs/API.md).

use crate::config::MAX_URL_LEN;
use crate::events::{events_for, now_ms, CheckKind};
use crate::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use std::time::Instant;
use vigil_core::dom_rules::{analyze_dom, DomSignals};
use vigil_core::lexical::analyze_url;
use vigil_core::scoring::Verdict;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Navigation,
    Redirect,
    Manual,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UrlCheckRequest {
    pub url: String,
    #[serde(default)]
    pub source: Option<Source>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomCheckRequest {
    pub url: String,
    pub signals: DomSignals,
}

#[derive(Debug, Serialize)]
pub struct CheckResponse {
    #[serde(flatten)]
    pub verdict: Verdict,
    pub rules_version: String,
    pub latency_ms: f64,
}

fn unprocessable(msg: &str) -> Response {
    (StatusCode::UNPROCESSABLE_ENTITY, msg.to_string()).into_response()
}

fn respond(st: &AppState, url: &str, v: Verdict, kind: CheckKind, started: Instant) -> Response {
    let latency_ms = started.elapsed().as_secs_f64() * 1000.0;
    if let Some(tx) = &st.events {
        for ev in events_for(&v, kind, now_ms()) {
            let _ = tx.send(ev); // dinleyen yoksa sessizce geç
        }
    }
    if st.settings.debug_log_urls {
        tracing::info!(verdict = ?v.verdict, latency_ms, url, "check");
    } else {
        tracing::info!(verdict = ?v.verdict, latency_ms, "check");
    }
    Json(CheckResponse { verdict: v, rules_version: st.vault.version.clone(), latency_ms }).into_response()
}

pub async fn health(State(st): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "rules_version": st.vault.version,
        "mode": "heuristic",
        "tranco_loaded": !st.vault.tranco.is_empty(),
    }))
}

pub async fn check_url(State(st): State<AppState>, Json(req): Json<UrlCheckRequest>) -> Response {
    let started = Instant::now();
    let _ = req.source;
    if req.url.len() > MAX_URL_LEN {
        return unprocessable("url çok uzun");
    }
    if let Some(v) = st.cache.get(&req.url) {
        return respond(&st, &req.url, v, CheckKind::Url, started);
    }
    match analyze_url(&req.url, &st.vault) {
        Some(v) => {
            st.cache.insert(req.url.clone(), v.clone());
            respond(&st, &req.url, v, CheckKind::Url, started)
        }
        None => unprocessable("yalnızca http/https adresleri analiz edilir"),
    }
}

pub async fn check_dom(State(st): State<AppState>, Json(req): Json<DomCheckRequest>) -> Response {
    let started = Instant::now();
    if req.url.len() > MAX_URL_LEN {
        return unprocessable("url çok uzun");
    }
    if let Err(e) = req.signals.validate() {
        return unprocessable(&e);
    }
    match analyze_dom(&req.url, &req.signals, &st.vault) {
        Some(v) => respond(&st, &req.url, v, CheckKind::Dom, started),
        None => unprocessable("yalnızca http/https adresleri analiz edilir"),
    }
}
