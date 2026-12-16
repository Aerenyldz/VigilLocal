use vigil_core::dom_rules::{analyze_dom, DomSignals};
use vigil_core::scoring::VerdictKind;
use vigil_core::Vault;

fn sig() -> DomSignals {
    DomSignals { is_https: true, ..Default::default() }
}

fn run(url: &str, s: DomSignals) -> vigil_core::scoring::Verdict {
    analyze_dom(url, &s, Vault::embedded()).unwrap()
}

#[test]
fn card_form_on_unknown_shop_warns() {
    let r = run("https://kucukdukkan-ornek.com/odeme", DomSignals { has_card_field: true, ..sig() });
    assert_eq!(r.verdict, VerdictKind::Warn, "{:?}", r.reasons);
    assert!(r.reasons.contains(&"CARD_FORM_ON_UNTRUSTED_DOMAIN".to_string()));
}

#[test]
fn brand_password_blocks_on_lookalike_page() {
    let r = run(
        "https://ziraat-giris.xyz/",
        DomSignals { has_password_field: true, brand_hits: vec!["ziraat".into()], ..sig() },
    );
    assert_eq!(r.verdict, VerdictKind::Block);
    assert!(r.reasons.contains(&"PASSWORD_FORM_WITH_BRAND:ziraat".to_string()), "{:?}", r.reasons);
    assert!(r.reasons.contains(&"BRAND_CONTENT_MISMATCH:ziraat".to_string()), "{:?}", r.reasons);
}

#[test]
fn plain_password_unknown_site_allows() {
    let r = run("https://kucukforum-ornek.com/giris", DomSignals { has_password_field: true, ..sig() });
    assert_eq!(r.verdict, VerdictKind::Allow, "{:?}", r.reasons);
}

#[test]
fn allowlisted_ignores_dom() {
    let r = run(
        "https://www.garantibbva.com.tr/",
        DomSignals { has_card_field: true, brand_hits: vec!["garanti".into()], ..sig() },
    );
    assert_eq!(r.verdict, VerdictKind::Allow);
}

#[test]
fn own_brand_not_mismatch() {
    let r = run("https://hgsmusteri.ptt.gov.tr/", DomSignals { has_card_field: true, brand_hits: vec!["ptt".into()], ..sig() });
    assert_eq!(r.verdict, VerdictKind::Allow);
}

#[test]
fn unknown_brand_ids_ignored() {
    let r = run(
        "https://kucukforum-ornek.com/",
        DomSignals { has_password_field: true, brand_hits: vec!["olmayan-marka".into()], ..sig() },
    );
    assert_eq!(r.verdict, VerdictKind::Allow, "{:?}", r.reasons);
}

#[test]
fn insecure_tckn_sms_and_external_action() {
    let r = run(
        "http://kucukdukkan-ornek.com/",
        DomSignals { has_tckn_field: true, has_sms_code_field: true, form_action_external: true, is_https: false, ..sig() },
    );
    for code in ["INSECURE_FORM", "TCKN_FORM_ON_UNTRUSTED_DOMAIN", "SMS_CODE_FORM_ON_UNTRUSTED_DOMAIN", "FORM_ACTION_EXTERNAL"] {
        assert!(r.reasons.iter().any(|x| x == code), "{code} yok: {:?}", r.reasons);
    }
    assert_eq!(r.verdict, VerdictKind::Block);
}

#[test]
fn no_sensitive_field_means_no_dom_signal() {
    let r = run("https://kucukforum-ornek.com/", DomSignals { form_action_external: true, is_https: false, brand_hits: vec!["ziraat".into()], ..sig() });
    assert!(r.reasons.is_empty(), "{:?}", r.reasons);
}

#[test]
fn extra_field_rejected() {
    let json = r#"{"has_card_field":true,"has_cvv_field":false,"has_expiry_field":false,"has_tckn_field":false,
        "has_sms_code_field":false,"has_password_field":false,"form_action_external":false,"is_https":true,
        "brand_hits":[],"card_value":"4111111111111111"}"#;
    assert!(serde_json::from_str::<DomSignals>(json).is_err());
}

#[test]
fn brand_hits_limits() {
    let many = DomSignals { brand_hits: (0..21).map(|i| format!("b{i}")).collect(), ..sig() };
    assert!(many.validate().is_err());
    let long = DomSignals { brand_hits: vec!["x".repeat(41)], ..sig() };
    assert!(long.validate().is_err());
    assert!(sig().validate().is_ok());
}

#[test]
fn local_dev_servers_never_scored_by_dom() {
    for url in ["http://localhost:5173/checkout", "http://192.168.1.1/login", "http://127.0.0.1:8080/pay"] {
        let r = run(url, DomSignals { has_card_field: true, has_password_field: true, is_https: false, ..sig() });
        assert_eq!(r.verdict, VerdictKind::Allow, "{url}: {:?}", r.reasons);
        assert!(r.reasons.is_empty(), "{url}: {:?}", r.reasons);
    }
}

// --- Sahte kurum sayfası: adreste ipucu yok, ilk adımda yalnızca plaka/telefon gibi masum bir alan var ---

#[test]
fn fake_ispark_fine_page_with_plate_form_is_blocked() {
    // Ahmet'in gerçekte karşılaştığı sayfa: zuck.cc, "İSPARK'tan bir Otopark Cezası Bildirimi mi aldınız?"
    let s = DomSignals { has_text_input: true, brand_hits: vec!["ispark".into()], scam_phrases: vec!["ceza".into()], ..sig() };
    let r = run("https://zuck.cc/tr/?qoz=zZ6ZG5#/index", s);
    assert_eq!(r.verdict, VerdictKind::Block, "{:?}", r.reasons);
    assert!(r.reasons.contains(&"BRAND_PAGE_WITH_FORM:ispark".to_string()), "{:?}", r.reasons);
    assert!(r.reasons.contains(&"SCAM_PAGE_TEXT:ceza".to_string()), "{:?}", r.reasons);
}

#[test]
fn brand_page_with_form_alone_warns() {
    let s = DomSignals { has_text_input: true, brand_hits: vec!["ibb".into()], ..sig() };
    assert_eq!(run("https://kucuk-haber-ornek.com/", s).verdict, VerdictKind::Warn);
}

#[test]
fn brand_mention_without_any_form_is_silent() {
    let s = DomSignals { brand_hits: vec!["ispark".into()], scam_phrases: vec!["ceza".into()], ..sig() };
    assert_eq!(run("https://kucuk-haber-ornek.com/ispark-ceza-haberi", s).verdict, VerdictKind::Allow);
}

#[test]
fn official_ispark_site_is_never_flagged() {
    let s = DomSignals { has_text_input: true, brand_hits: vec!["ispark".into()], scam_phrases: vec!["ceza".into()], ..sig() };
    assert_eq!(run("https://ispark.istanbul/otopark-ceza", s).verdict, VerdictKind::Allow);
}

#[test]
fn unknown_scam_phrase_ids_are_ignored_and_old_clients_still_parse() {
    let s = DomSignals { has_text_input: true, scam_phrases: vec!["uydurma".into()], ..sig() };
    assert_eq!(run("https://kucuk-haber-ornek.com/", s).verdict, VerdictKind::Allow);
    let old = r#"{"has_card_field":false,"has_cvv_field":false,"has_expiry_field":false,"has_tckn_field":false,
        "has_sms_code_field":false,"has_password_field":false,"form_action_external":false,"is_https":true,"brand_hits":[]}"#;
    assert!(serde_json::from_str::<DomSignals>(old).is_ok(), "yeni alanlar eski eklentiyi bozmamalı");
    let many = DomSignals { scam_phrases: (0..11).map(|i| format!("p{i}")).collect(), ..sig() };
    assert!(many.validate().is_err());
}
