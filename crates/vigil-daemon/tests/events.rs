//! Motor, kontrol sonuçlarını masaüstü uygulamasına olay olarak yayınlar (tam URL asla yok).
use axum::body::Body;
use axum::http::{Request, StatusCode};
use std::sync::Arc;
use tokio::sync::broadcast;
use tower::ServiceExt;
use vigil_core::scoring::VerdictKind;
use vigil_core::Vault;
use vigil_daemon::config::Settings;
use vigil_daemon::events::{CheckKind, EngineEvent};
use vigil_daemon::build_app_with_events;

const EXT: &str = "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn post(path: &str, body: &str) -> Request<Body> {
    Request::post(path)
        .header("host", "127.0.0.1:8765")
        .header("origin", EXT)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn setup() -> (axum::Router, broadcast::Receiver<EngineEvent>) {
    let (tx, rx) = broadcast::channel(16);
    (build_app_with_events(Settings::default(), Arc::new(Vault::embedded().clone()), Some(tx)), rx)
}

#[tokio::test]
async fn block_emits_checked_and_threat_without_full_url() {
    let (app, mut rx) = setup();
    let r = app.oneshot(post("/v1/check/url", r#"{"url":"https://ptt-odeme-tr.xyz/borc?tc=12345678901"}"#)).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert!(matches!(rx.try_recv().unwrap(), EngineEvent::Checked { .. }));
    match rx.try_recv().unwrap() {
        EngineEvent::Threat(t) => {
            assert_eq!(t.verdict, VerdictKind::Block);
            assert_eq!(t.host, "ptt-odeme-tr.xyz");
            assert_eq!(t.kind, CheckKind::Url);
            assert!(t.reasons.iter().any(|r| r.starts_with("BRAND_IMPERSONATION")));
            let json = serde_json::to_string(&t).unwrap();
            assert!(!json.contains("borc?tc") && !json.contains("12345678901"), "tam URL sızdı: {json}");
        }
        other => panic!("tehdit olayı bekleniyordu: {other:?}"),
    }
}

#[tokio::test]
async fn allow_emits_only_checked() {
    let (app, mut rx) = setup();
    app.oneshot(post("/v1/check/url", r#"{"url":"https://www.ptt.gov.tr/"}"#)).await.unwrap();
    assert!(matches!(rx.try_recv().unwrap(), EngineEvent::Checked { .. }));
    assert!(rx.try_recv().is_err());
}

#[tokio::test]
async fn dom_warn_is_a_threat_event_of_kind_dom() {
    let (app, mut rx) = setup();
    let body = r#"{"url":"https://kucukdukkan-ornek.com/","signals":{"has_card_field":true,"has_cvv_field":false,
      "has_expiry_field":false,"has_tckn_field":false,"has_sms_code_field":false,"has_password_field":false,
      "form_action_external":false,"is_https":true,"brand_hits":[]}}"#;
    app.oneshot(post("/v1/check/dom", body)).await.unwrap();
    // Sayfa analizi "kontrol edilen link" sayacına girmez: ilk olay doğrudan tehdit olayıdır.
    match rx.try_recv().unwrap() {
        EngineEvent::Threat(t) => {
            assert_eq!(t.verdict, VerdictKind::Warn);
            assert_eq!(t.kind, CheckKind::Dom);
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn cached_block_still_reported() {
    let (app, mut rx) = setup();
    for _ in 0..2 {
        app.clone().oneshot(post("/v1/check/url", r#"{"url":"https://ptt-odeme-tr.xyz/"}"#)).await.unwrap();
    }
    let threats = std::iter::from_fn(|| rx.try_recv().ok()).filter(|e| matches!(e, EngineEvent::Threat(_))).count();
    assert_eq!(threats, 2);
}
