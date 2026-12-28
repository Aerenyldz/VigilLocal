use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair};
use std::net::IpAddr;
use std::sync::Arc;
use time::{Duration as TimeDuration, OffsetDateTime};
use tower::ServiceExt;
use vigil_core::Vault;
use vigil_daemon::config::Settings;
use vigil_daemon::tls_probe::{is_forbidden_ip, parse_cert_der};
use vigil_daemon::build_app;

const EXT: &str = "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn make_cert_der(org: &str, cn: &str, age_days: i64, valid_days: i64) -> Vec<u8> {
    let kp = KeyPair::generate().unwrap();
    let mut params = CertificateParams::new(vec!["ornek-test.invalid".to_string()]).unwrap();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::OrganizationName, org);
    dn.push(DnType::CommonName, cn);
    params.distinguished_name = dn;
    let now = OffsetDateTime::now_utc();
    params.not_before = now - TimeDuration::days(age_days);
    params.not_after = params.not_before + TimeDuration::days(valid_days);
    params.self_signed(&kp).unwrap().der().to_vec()
}

#[test]
fn ssrf_guard_blocks_all_private_and_special_ips() {
    for ip in [
        "127.0.0.1", "127.0.0.2", "10.0.0.1", "172.16.0.1", "192.168.1.1",
        "169.254.169.254", "100.64.0.1", "0.0.0.0", "224.0.0.1", "192.0.2.1",
        "::1", "::", "fc00::1", "fd12::1", "fe80::1", "::ffff:127.0.0.1", "::ffff:10.0.0.5",
    ] {
        assert!(is_forbidden_ip(ip.parse::<IpAddr>().unwrap()), "izin verilmemeliydi: {ip}");
    }
    for ip in ["1.1.1.1", "8.8.8.8", "93.184.216.34", "2606:2800:220:1:248:1893:25c8:1946"] {
        assert!(!is_forbidden_ip(ip.parse::<IpAddr>().unwrap()), "genel IP engellenmemeliydi: {ip}");
    }
}

#[test]
fn parse_cert_der_classifies_age_issuer_and_validity() {
    let now = OffsetDateTime::now_utc().unix_timestamp();

    let le_3d = make_cert_der("Let's Encrypt", "R11", 3, 90);
    let s1 = parse_cert_der(&le_3d, now, true).unwrap();
    assert_eq!(s1.cert_age_days, Some(3));
    assert!(s1.is_free_dv_ca);
    assert_eq!(s1.issuer_name.as_deref(), Some("Let's Encrypt"));
    assert!(!s1.cert_invalid_or_self_signed);

    let zero_10d = make_cert_der("ZeroSSL", "ZeroSSL RSA", 10, 90);
    let s2 = parse_cert_der(&zero_10d, now, true).unwrap();
    assert_eq!(s2.cert_age_days, Some(10));
    assert!(s2.is_free_dv_ca);
    assert_eq!(s2.issuer_name.as_deref(), Some("ZeroSSL"));

    let digicert = make_cert_der("DigiCert Inc", "DigiCert G2", 60, 365);
    let s3 = parse_cert_der(&digicert, now, true).unwrap();
    assert_eq!(s3.cert_age_days, Some(60));
    assert!(!s3.is_free_dv_ca);
    assert!(!s3.cert_invalid_or_self_signed);

    let unverified = parse_cert_der(&digicert, now, false).unwrap();
    assert!(unverified.cert_invalid_or_self_signed);

    let expired = make_cert_der("Let's Encrypt", "R11", 100, 90);
    let s4 = parse_cert_der(&expired, now, true).unwrap();
    assert!(s4.cert_invalid_or_self_signed);
}

#[tokio::test]
async fn check_tls_route_skips_allowlist_local_http_and_rejects_bad_origin() {
    let app = build_app(Settings::default(), Arc::new(Vault::embedded().clone()));
    let dom = r#"{"has_card_field":true,"has_cvv_field":false,"has_expiry_field":false,"has_tckn_field":false,"has_sms_code_field":false,"has_password_field":false,"form_action_external":false,"is_https":true,"brand_hits":[]}"#;

    // Bad origin -> 403
    let r_bad = app.clone().oneshot(
        Request::post("/v1/check/tls")
            .header("host", "127.0.0.1:8765")
            .header("origin", "https://evil.com")
            .header("content-type", "application/json")
            .body(Body::from(format!(r#"{{"url":"https://www.turkiye.gov.tr/","signals":{dom}}}"#)))
            .unwrap(),
    ).await.unwrap();
    assert_eq!(r_bad.status(), StatusCode::FORBIDDEN);

    // Allowlisted -> immediate ALLOW without network probe
    let r_allow = app.clone().oneshot(
        Request::post("/v1/check/tls")
            .header("host", "127.0.0.1:8765")
            .header("origin", EXT)
            .header("content-type", "application/json")
            .body(Body::from(format!(r#"{{"url":"https://www.turkiye.gov.tr/","signals":{dom}}}"#)))
            .unwrap(),
    ).await.unwrap();
    assert_eq!(r_allow.status(), StatusCode::OK);
    let j: serde_json::Value = serde_json::from_slice(&to_bytes(r_allow.into_body(), 1 << 20).await.unwrap()).unwrap();
    assert_eq!(j["verdict"], "ALLOW");

    // Local / HTTP -> immediate ALLOW without network probe
    let r_local = app.oneshot(
        Request::post("/v1/check/tls")
            .header("host", "127.0.0.1:8765")
            .header("origin", EXT)
            .header("content-type", "application/json")
            .body(Body::from(format!(r#"{{"url":"http://127.0.0.1:8080/login","signals":{dom}}}"#)))
            .unwrap(),
    ).await.unwrap();
    assert_eq!(r_local.status(), StatusCode::OK);
    let j2: serde_json::Value = serde_json::from_slice(&to_bytes(r_local.into_body(), 1 << 20).await.unwrap()).unwrap();
    assert_eq!(j2["verdict"], "ALLOW");
}
