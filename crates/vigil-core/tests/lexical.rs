use std::time::Instant;
use vigil_core::lexical::analyze_url;
use vigil_core::scoring::{combine, decide, Signal, VerdictKind};
use vigil_core::Vault;

fn v() -> &'static Vault {
    Vault::embedded()
}

#[test]
fn combine_and_decide() {
    let s = vec![
        Signal::new("BRAND_IMPERSONATION", Some("ptt".into())),
        Signal::new("SCAM_KEYWORD", Some("odeme".into())),
        Signal::new("SUSPICIOUS_TLD", Some(".xyz".into())),
    ];
    assert_eq!(combine(&s), 0.69);
    assert_eq!(decide(0.30), VerdictKind::Allow);
    assert_eq!(decide(0.31), VerdictKind::Warn);
    assert_eq!(decide(0.65), VerdictKind::Warn);
    assert_eq!(decide(0.66), VerdictKind::Block);
    assert_eq!(combine(&[]), 0.0);
}

#[test]
fn reasons_sorted_by_weight_then_code() {
    let r = analyze_url("https://ptt-odeme-tr.xyz/", v()).unwrap();
    assert_eq!(r.reasons, vec!["BRAND_IMPERSONATION:ptt", "SUSPICIOUS_TLD:.xyz", "SCAM_KEYWORD:odeme"]);
    assert_eq!(r.score, 0.69);
    assert_eq!(r.matched_brand.as_deref(), Some("ptt"));
}

#[test]
fn brand_precedence() {
    let r = analyze_url("https://ptt-odeme-tr.xyz/", v()).unwrap();
    assert!(!r.reasons.iter().any(|x| x.starts_with("BRAND_LOOKALIKE")));

    let r = analyze_url("https://g00gle.com/", v()).unwrap();
    assert_eq!(r.reasons, vec!["BRAND_LOOKALIKE:google"]);
    assert_eq!(r.verdict, VerdictKind::Block);

    let ascii = idna::domain_to_ascii("рtt-borc.com").unwrap(); // ilk harf Kiril "р"
    let r = analyze_url(&format!("https://{ascii}/"), v()).unwrap();
    assert_eq!(r.reasons[0], "BRAND_LOOKALIKE:ptt");
    assert!(r.reasons.iter().any(|x| x == "MIXED_SCRIPT"));
    assert_eq!(r.verdict, VerdictKind::Block);
}

#[test]
fn only_one_brand_signal_counts() {
    let r = analyze_url("https://hgs.ptt.gov.tr.odeme-panel.cfd/", v()).unwrap();
    let brand_signals = r.reasons.iter().filter(|x| x.starts_with("BRAND_")).count();
    assert_eq!(brand_signals, 1, "{:?}", r.reasons);
}

#[test]
fn no_false_brand_on_generic_words() {
    for u in ["https://garantiliurun.com/", "https://aptteknik.com/", "https://pineapple.com/", "https://my-finance.com/", "https://devlet-haber.com/"] {
        let r = analyze_url(u, v()).unwrap();
        assert_eq!(r.verdict, VerdictKind::Allow, "{u}: {:?}", r.reasons);
        assert!(!r.reasons.iter().any(|x| x.starts_with("BRAND_")), "{u}: {:?}", r.reasons);
    }
}

#[test]
fn local_dev_hosts_silent() {
    for u in ["http://127.0.0.1:3000/", "http://localhost:5173/", "http://192.168.1.10/", "http://[::1]:8080/"] {
        let r = analyze_url(u, v()).unwrap();
        assert_eq!(r.verdict, VerdictKind::Allow, "{u}");
        assert!(r.reasons.is_empty(), "{u}: {:?}", r.reasons);
    }
}

#[test]
fn non_http_returns_none() {
    assert!(analyze_url("javascript:alert(1)", v()).is_none());
    assert!(analyze_url("chrome://settings", v()).is_none());
}

#[test]
fn jaro_winkler_pinned() {
    assert!((strsim::jaro_winkler("martha", "marhta") - 0.9611).abs() < 1e-4);
    assert!((strsim::jaro_winkler("dixon", "dicksonx") - 0.8133).abs() < 1e-4);
}

#[test]
fn lexical_speed() {
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/url_cases.json")).unwrap();
    let cases: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let urls: Vec<String> = cases["cases"].as_array().unwrap().iter().map(|c| c["url"].as_str().unwrap().to_string()).collect();
    let _ = analyze_url(&urls[0], v()); // ısınma
    let n = urls.len() * 25;
    let t = Instant::now();
    for _ in 0..25 {
        for u in &urls {
            let _ = analyze_url(u, v());
        }
    }
    let avg_ms = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
    assert!(avg_ms < 2.0, "ortalama {avg_ms:.3} ms");
}
