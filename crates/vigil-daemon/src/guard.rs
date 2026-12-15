//! Erişim korumaları: Host başlığı (DNS rebinding) ve eklenti Origin'i (web sitelerinin yerel servisi çağırması).

use crate::AppState;
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

pub async fn host_guard(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let port = st.settings.port;
    let ok = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .map(|h| h == format!("127.0.0.1:{port}") || h == format!("localhost:{port}"))
        .unwrap_or(false);
    if !ok {
        return (StatusCode::FORBIDDEN, "host reddedildi").into_response();
    }
    next.run(req).await
}

/// `chrome-extension://` + 32 harf (a–p).
pub fn extension_id(origin: &str) -> Option<&str> {
    let id = origin.strip_prefix("chrome-extension://")?;
    (id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))).then_some(id)
}

pub async fn origin_guard(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let origin = req.headers().get(header::ORIGIN).and_then(|o| o.to_str().ok()).map(str::to_string);
    let allowed = match origin.as_deref() {
        Some(o) => match extension_id(o) {
            Some(id) => st.settings.allowed_extension_ids.is_empty() || st.settings.allowed_extension_ids.iter().any(|x| x == id),
            None => false,
        },
        None => st.settings.dev_allow_no_origin,
    };
    if !allowed {
        return (StatusCode::FORBIDDEN, "origin reddedildi").into_response();
    }
    let mut resp = if req.method() == Method::OPTIONS {
        let mut r = StatusCode::NO_CONTENT.into_response();
        let h = r.headers_mut();
        h.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, POST, OPTIONS"));
        h.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("content-type"));
        h.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));
        r
    } else {
        next.run(req).await
    };
    if let Some(o) = origin {
        if let Ok(v) = HeaderValue::from_str(&o) {
            resp.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, v);
            resp.headers_mut().insert(header::VARY, HeaderValue::from_static("Origin"));
        }
    }
    resp
}
