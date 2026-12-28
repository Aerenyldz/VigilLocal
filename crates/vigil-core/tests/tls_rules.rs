use vigil_core::dom_rules::{analyze_dom_with_tls, DomSignals};
use vigil_core::scoring::VerdictKind;
use vigil_core::tls_rules::{is_free_dv_issuer, TlsSignals};
use vigil_core::Vault;

fn sig() -> DomSignals {
    DomSignals { is_https: true, ..Default::default() }
}

fn free_cert(days: u32, issuer: &str) -> TlsSignals {
    TlsSignals {
        cert_age_days: Some(days),
        is_free_dv_ca: true,
        issuer_name: Some(issuer.into()),
        cert_invalid_or_self_signed: false,
    }
}

#[test]
fn detects_free_dv_issuers() {
    assert_eq!(is_free_dv_issuer("C=US, O=Let's Encrypt, CN=R11"), Some("Let's Encrypt"));
    assert_eq!(is_free_dv_issuer("C=AT, O=ZeroSSL, CN=ZeroSSL RSA Domain Secure Site CA"), Some("ZeroSSL"));
    assert_eq!(is_free_dv_issuer("C=US, O=Google Trust Services, CN=WE1"), Some("Google Trust Services"));
    assert_eq!(is_free_dv_issuer("C=US, O=Cloudflare, Inc., CN=Cloudflare Inc ECC CA-3"), Some("Cloudflare"));
    assert_eq!(is_free_dv_issuer("C=NO, O=Buypass AS-983163327, CN=Buypass Class 2 CA 5"), Some("Buypass"));
    assert_eq!(is_free_dv_issuer("C=US, O=DigiCert Inc, CN=DigiCert Global G2 TLS RSA SHA256 2020 CA1"), None);
}

#[test]
fn clean_site_with_new_lets_encrypt_cert_stays_allow() {
    let r = analyze_dom_with_tls("https://temiz-blog-ornek.com/", &sig(), Some(&free_cert(2, "Let's Encrypt")), Vault::embedded()).unwrap();
    assert_eq!(r.verdict, VerdictKind::Allow, "{:?}", r.reasons);
    assert!(r.reasons.is_empty());
}

#[test]
fn card_form_plus_3d_free_cert_warns_not_false_block() {
    let s = DomSignals { has_card_field: true, ..sig() };
    let r = analyze_dom_with_tls("https://kucukdukkan-ornek.com/odeme", &s, Some(&free_cert(3, "Let's Encrypt")), Vault::embedded()).unwrap();
    // 1 - (1 - 0.45) * (1 - 0.25) = 0.5875 -> 0.59 (WARN)
    assert_eq!(r.verdict, VerdictKind::Warn, "{:?}", r.reasons);
    assert!(r.reasons.contains(&"TLS_NEW_FREE_CERT_7D:3 gün".into()));
}

#[test]
fn fake_brand_form_plus_3d_free_cert_escalates_to_block() {
    let s = DomSignals { has_text_input: true, brand_hits: vec!["ispark".into()], ..sig() };
    let r = analyze_dom_with_tls("https://zuck-ornek.cc/", &s, Some(&free_cert(3, "Let's Encrypt")), Vault::embedded()).unwrap();
    // 1 - (1 - 0.55) * (1 - 0.25) = 0.6625 -> 0.66 (BLOCK)
    assert_eq!(r.verdict, VerdictKind::Block, "{:?}", r.reasons);
}

#[test]
fn tckn_scam_phrase_plus_new_zerossl_scores_accurately() {
    let s = DomSignals { has_tckn_field: true, scam_phrases: vec!["iade".into()], ..sig() };
    // 1 - (1 - 0.40) * (1 - 0.30) * (1 - 0.15) = 0.643 -> 0.64 (WARN)
    let r10 = analyze_dom_with_tls("https://ornek-kampanya.net/", &s, Some(&free_cert(10, "ZeroSSL")), Vault::embedded()).unwrap();
    assert_eq!(r10.verdict, VerdictKind::Warn, "{:?}", r10.reasons);
    assert_eq!(r10.score, 0.64);
    assert!(r10.reasons.contains(&"TLS_NEW_FREE_CERT_14D:10 gün".into()));

    // 1 - (1 - 0.40) * (1 - 0.30) * (1 - 0.25) = 0.685 -> 0.69 (BLOCK)
    let r3 = analyze_dom_with_tls("https://ornek-kampanya.net/", &s, Some(&free_cert(3, "ZeroSSL")), Vault::embedded()).unwrap();
    assert_eq!(r3.verdict, VerdictKind::Block, "{:?}", r3.reasons);
    assert_eq!(r3.score, 0.69);
    assert!(r3.reasons.contains(&"TLS_NEW_FREE_CERT_7D:3 gün".into()));
}

#[test]
fn self_signed_cert_warns_and_blocks_with_card_form() {
    let bad = TlsSignals { cert_age_days: Some(2), is_free_dv_ca: false, issuer_name: None, cert_invalid_or_self_signed: true };
    let r1 = analyze_dom_with_tls("https://kucuk-ornek.com/", &sig(), Some(&bad), Vault::embedded()).unwrap();
    assert_eq!(r1.verdict, VerdictKind::Warn);

    let r2 = analyze_dom_with_tls("https://kucuk-ornek.com/", &DomSignals { has_card_field: true, ..sig() }, Some(&bad), Vault::embedded()).unwrap();
    assert_eq!(r2.verdict, VerdictKind::Block);
}

#[test]
fn allowlisted_official_site_with_1d_free_cert_is_allowed() {
    let r = analyze_dom_with_tls("https://www.turkiye.gov.tr/", &DomSignals { has_tckn_field: true, ..sig() }, Some(&free_cert(1, "Let's Encrypt")), Vault::embedded()).unwrap();
    assert_eq!(r.verdict, VerdictKind::Allow);
}
