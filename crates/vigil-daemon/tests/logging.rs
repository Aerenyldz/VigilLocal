//! Ayrı test ikilisi: tracing'in global "ilgi" önbelleği paralel testlerle yarışmasın diye tek başına çalışır.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use std::io::Write;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
use vigil_core::Vault;
use vigil_daemon::{build_app, config::Settings};

const EXT: &str = "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn post(path: &str, body: &str) -> Request<Body> {
    Request::post(path)
        .header("host", "127.0.0.1:8765")
        .header("content-type", "application/json")
        .header("origin", EXT)
        .body(Body::from(body.to_string()))
        .unwrap()
}

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);
impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn urls_not_logged() {
    let buf = Buf::default();
    let w = buf.clone();
    let sub = tracing_subscriber::fmt().with_writer(move || w.clone()).with_max_level(tracing::Level::TRACE).finish();
    let _g = tracing::subscriber::set_default(sub);
    let app = build_app(Settings::default(), Arc::new(Vault::embedded().clone()));
    let r = app.oneshot(post("/v1/check/url", r#"{"url":"https://gizli-ornek-adres.xyz/"}"#)).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let logged = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
    assert!(logged.contains("verdict"), "karar logu yazılmalı: {logged}");
    assert!(!logged.contains("gizli-ornek-adres"), "URL loglandı: {logged}");
}

