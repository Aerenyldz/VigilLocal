use vigil_core::dom_rules::{analyze_dom, DomSignals};
use vigil_core::exfil::{analyze_exfil, ExfilCheck};
use vigil_core::scoring::VerdictKind;
use vigil_core::Vault;

fn check(req: ExfilCheck) -> vigil_core::scoring::Verdict {
    analyze_exfil(&req, Vault::embedded()).unwrap()
}

#[test]
fn known_exfil_endpoints_block_with_sensitive_form_or_payload() {
    let cases = [
        "https://api.telegram.org/bot123:abc/sendMessage",
        "https://discord.com/api/webhooks/123/xyz",
        "https://discordapp.com/api/webhooks/123/xyz",
        "https://formspree.io/f/abcdef",
        "https://docs.google.com/forms/d/e/1FAIpQLSc/formResponse",
        "https://185.123.45.67/collect.php",
    ];
    for target in cases {
        let r = check(ExfilCheck {
            page_url: "https://sahte-odeme-ornek.com/kart".into(),
            target_url: target.into(),
            method: "POST".into(),
            has_sensitive_payload: false,
            page_has_sensitive_form: true,
        });
        assert_eq!(r.verdict, VerdictKind::Block, "{target}: {:?}", r.reasons);
        assert!(r.reasons.iter().any(|x| x.starts_with("EXFIL_KNOWN_ENDPOINT:")), "{target}: {:?}", r.reasons);
    }
}

#[test]
fn cross_domain_sensitive_payload_blocks_unknown_target() {
    let r = check(ExfilCheck {
        page_url: "https://kucukdukkan-ornek.com/odeme".into(),
        target_url: "https://veri-toplayici-baska.net/api/card".into(),
        method: "POST".into(),
        has_sensitive_payload: true,
        page_has_sensitive_form: true,
    });
    assert_eq!(r.verdict, VerdictKind::Block, "{:?}", r.reasons);
    assert!(r.reasons.contains(&"EXFIL_SENSITIVE_CROSS_DOMAIN:veri-toplayici-baska.net".into()));
}

#[test]
fn trusted_payment_processors_and_banks_are_allowed() {
    for target in [
        "https://api.iyzico.com/payment/auth",
        "https://www.paytr.com/odeme/api/get-token",
        "https://bkm.com.tr/acs",
        "https://posnet.yapikredi.com.tr/PosnetWebService",
        "https://sanalpos.garantibbva.com.tr/servlet/gt3dengine",
    ] {
        let r = check(ExfilCheck {
            page_url: "https://kucukdukkan-ornek.com/odeme".into(),
            target_url: target.into(),
            method: "POST".into(),
            has_sensitive_payload: true,
            page_has_sensitive_form: true,
        });
        assert_eq!(r.verdict, VerdictKind::Allow, "{target}: {:?}", r.reasons);
    }
}

#[test]
fn analytics_beacon_without_sensitive_payload_is_allowed() {
    let r = check(ExfilCheck {
        page_url: "https://kucukdukkan-ornek.com/odeme".into(),
        target_url: "https://www.google-analytics.com/g/collect".into(),
        method: "BEACON".into(),
        has_sensitive_payload: false,
        page_has_sensitive_form: true,
    });
    assert_eq!(r.verdict, VerdictKind::Allow, "{:?}", r.reasons);
}

#[test]
fn unknown_cross_domain_post_without_visible_sensitive_payload_warns() {
    let r = check(ExfilCheck {
        page_url: "https://kucukdukkan-ornek.com/odeme".into(),
        target_url: "https://baska-sunucu.com/submit".into(),
        method: "POST".into(),
        has_sensitive_payload: false,
        page_has_sensitive_form: true,
    });
    assert_eq!(r.verdict, VerdictKind::Warn, "{:?}", r.reasons);
    assert!(r.reasons.contains(&"EXFIL_CROSS_DOMAIN_POST:baska-sunucu.com".into()));
}

#[test]
fn allowlisted_origin_page_is_always_allowed() {
    let r = check(ExfilCheck {
        page_url: "https://www.trendyol.com/sepet".into(),
        target_url: "https://baska-sunucu.com/submit".into(),
        method: "POST".into(),
        has_sensitive_payload: true,
        page_has_sensitive_form: true,
    });
    assert_eq!(r.verdict, VerdictKind::Allow);
}

#[test]
fn dom_signals_integrate_exfil_flags_and_reject_oversized_labels() {
    let s = DomSignals {
        is_https: true,
        has_card_field: true,
        exfil_known_endpoint: Some("api.telegram.org".into()),
        ..Default::default()
    };
    let r = analyze_dom("https://kucukdukkan-ornek.com/", &s, Vault::embedded()).unwrap();
    assert_eq!(r.verdict, VerdictKind::Block);
    assert!(r.reasons.contains(&"EXFIL_KNOWN_ENDPOINT:api.telegram.org".into()));

    let bad = DomSignals { exfil_known_endpoint: Some("a".repeat(121)), ..Default::default() };
    assert!(bad.validate().is_err());
    let bad2 = DomSignals { exfil_cross_domain_target: Some("a".repeat(121)), ..Default::default() };
    assert!(bad2.validate().is_err());
}
