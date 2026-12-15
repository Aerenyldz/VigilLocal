use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use std::io::Write;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
use vigil_core::Vault;
use vigil_daemon::{build_app, config::Settings};

const EXT: &str = "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn app(s: Settings) -> axum::Router {
    build_app(s, Arc::new(Vault::embedded().clone()))
}

fn default_app() -> axum::Router {
    app(Settings::default())
}

fn post(path: &str, body: &str, origin: Option<&str>) -> Request<Body> {
    let mut b = Request::post(path).header("host", "127.0.0.1:8765").header("content-type", "application/json");
    if let Some(o) = origin {
        b = b.header("origin", o);
    }
    b.body(Body::from(body.to_string())).unwrap()
}

async fn json(resp: axum::response::Response) -> serde_json::Value {
    serde_json::from_slice(&to_bytes(resp.into_body(), 1 << 20).await.unwrap()).unwrap()
}

#[tokio::test]
async fn health_ok() {
    let r = default_app()
        .oneshot(Request::get("/health").header("host", "127.0.0.1:8765").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let j = json(r).await;
    assert_eq!(j["status"], "ok");
    assert_eq!(j["mode"], "heuristic");
    assert_eq!(j["tranco_loaded"], false);
}

#[tokio::test]
async fn check_url_block() {
    let r = default_app().oneshot(post("/v1/check/url", r#"{"url":"https://ptt-odeme-tr.xyz/"}"#, Some(EXT))).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(r.headers().get("access-control-allow-origin").unwrap(), EXT);
    let j = json(r).await;
    assert_eq!(j["verdict"], "BLOCK");
    assert_eq!(j["rules_version"].as_str().unwrap().len(), 12);
    assert!(j["latency_ms"].is_number());
}

#[tokio::test]
async fn check_dom_warns_on_card_form() {
    let body = r#"{"url":"https://kucukdukkan-ornek.com/","signals":{"has_card_field":true,"has_cvv_field":false,
      "has_expiry_field":false,"has_tckn_field":false,"has_sms_code_field":false,"has_password_field":false,
      "form_action_external":false,"is_https":true,"brand_hits":[]}}"#;
    let r = default_app().oneshot(post("/v1/check/dom", body, Some(EXT))).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(json(r).await["verdict"], "WARN");
}

#[tokio::test]
async fn wrong_host_403() {
    let r = default_app()
        .oneshot(Request::get("/health").header("host", "evil.com").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn web_origin_403() {
    let r = default_app().oneshot(post("/v1/check/url", r#"{"url":"https://a.com"}"#, Some("https://evil.com"))).await.unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn missing_origin_403() {
    let r = default_app().oneshot(post("/v1/check/url", r#"{"url":"https://a.com"}"#, None)).await.unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn pinned_extension_ids_enforced() {
    let s = Settings { allowed_extension_ids: vec!["b".repeat(32)], ..Settings::default() };
    let r = app(s).oneshot(post("/v1/check/url", r#"{"url":"https://a.com"}"#, Some(EXT))).await.unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn dev_flag_allows_no_origin() {
    let s = Settings { dev_allow_no_origin: true, ..Settings::default() };
    let r = app(s).oneshot(post("/v1/check/url", r#"{"url":"https://a.com"}"#, None)).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
}

#[tokio::test]
async fn preflight_answers_for_extension() {
    let req = Request::builder()
        .method("OPTIONS")
        .uri("/v1/check/url")
        .header("host", "127.0.0.1:8765")
        .header("origin", EXT)
        .header("access-control-request-method", "POST")
        .body(Body::empty())
        .unwrap();
    let r = default_app().oneshot(req).await.unwrap();
    assert!(r.status().is_success());
    assert_eq!(r.headers().get("access-control-allow-origin").unwrap(), EXT);
}

#[tokio::test]
async fn rejects_oversize_and_extra_fields() {
    let long = format!(r#"{{"url":"https://a.com/{}"}}"#, "x".repeat(5000));
    assert_eq!(default_app().oneshot(post("/v1/check/url", &long, Some(EXT))).await.unwrap().status(), StatusCode::UNPROCESSABLE_ENTITY);

    let huge = format!("{{{}}}", " ".repeat(20000));
    assert_eq!(default_app().oneshot(post("/v1/check/url", &huge, Some(EXT))).await.unwrap().status(), StatusCode::PAYLOAD_TOO_LARGE);

    assert_eq!(
        default_app().oneshot(post("/v1/check/url", r#"{"url":"javascript:alert(1)"}"#, Some(EXT))).await.unwrap().status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        default_app().oneshot(post("/v1/check/url", r#"{"url":"https://a.com","value":"4111"}"#, Some(EXT))).await.unwrap().status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let leak = r#"{"url":"https://a.com","signals":{"card_value":"4111"}}"#;
    assert_eq!(default_app().oneshot(post("/v1/check/dom", leak, Some(EXT))).await.unwrap().status(), StatusCode::UNPROCESSABLE_ENTITY);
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
    let r = default_app().oneshot(post("/v1/check/url", r#"{"url":"https://gizli-ornek-adres.xyz/"}"#, Some(EXT))).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let logged = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
    assert!(logged.contains("verdict"), "karar logu yazılmalı: {logged}");
    assert!(!logged.contains("gizli-ornek-adres"), "URL loglandı: {logged}");
}

#[test]
fn tranco_file_loading() {
    let dir = std::env::temp_dir().join(format!("vigil-tranco-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("t.txt");
    std::fs::write(&f, "Example.COM\n\nornek.net\n").unwrap();
    let set = vigil_daemon::load_tranco(&f);
    assert!(set.contains("example.com") && set.contains("ornek.net") && set.len() == 2);
    assert!(vigil_daemon::load_tranco(&dir.join("yok.txt")).is_empty());
    std::fs::remove_dir_all(&dir).ok();
}
