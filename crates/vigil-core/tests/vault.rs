use vigil_core::vault::{KeywordMode, Vault};

#[test]
fn vault_loads_and_is_consistent() {
    let v = Vault::embedded();
    for s in ["gov.tr", "pol.tr", "tsk.tr", "edu.tr", "bel.tr", "k12.tr"] {
        assert!(v.official_suffixes.contains(s), "eksik resmi ikinci düzey: {s}");
    }
    assert!(v.brands.len() >= 50, "marka sayısı: {}", v.brands.len());
    assert!(v.tr_domains.len() >= 100, "TR domain sayısı: {}", v.tr_domains.len());
    let mut ids: Vec<&str> = v.brands.iter().map(|b| b.id.as_str()).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n, "marka id'leri benzersiz olmalı");

    let ptt = v.brands.iter().find(|b| b.id == "ptt").expect("ptt markası");
    assert!(ptt.official_domains.iter().any(|d| d == "ptt.gov.tr"));
    assert!(ptt.keywords.iter().any(|k| k.text == "ptt" && k.mode == KeywordMode::ExactToken));

    for b in &v.brands {
        for k in &b.keywords {
            assert_eq!(k.text, k.text.to_lowercase(), "{}: küçük harf olmalı", k.text);
            assert!(k.text.is_ascii(), "{}: ASCII olmalı", k.text);
            if k.fuzzy {
                assert!(k.text.len() >= 5, "{}: fuzzy için kısa", k.text);
            }
            if k.mode == KeywordMode::Substring {
                assert!(k.text.len() >= 5, "{}: substring için kısa", k.text);
            }
        }
    }
    for id in ["ptt", "hgs", "edevlet", "ziraat", "garanti", "google", "ispark", "ibb"] {
        assert!(v.brands.iter().any(|b| b.id == id), "zorunlu marka id: {id}");
    }
    assert!(v.hosting_platforms.iter().any(|p| p == "github.io"));
    assert!(v.hosting_platforms.iter().any(|p| p == "docs.google.com"));
    assert!(v.shorteners.contains("bit.ly"));
    assert!(v.risky_tlds.contains("xyz"));
    assert!(v.scam_keywords.iter().all(|k| k.len() >= 4));
    assert_eq!(v.version.len(), 12);
}

#[test]
fn every_reason_code_has_text() {
    let codes = [
        "ALLOWLISTED", "BRAND_LOOKALIKE", "BRAND_IMPERSONATION", "MIXED_SCRIPT", "BRAND_FUZZY",
        "AT_SIGN_IN_URL", "IP_HOST", "SUSPICIOUS_TLD", "EXCESSIVE_SUBDOMAINS", "SCAM_KEYWORD",
        "HOSTED_ON_SHARED_PLATFORM", "URL_SHORTENER", "LONG_HOST", "IDN_DOMAIN", "INSECURE_FORM",
        "CARD_FORM_ON_UNTRUSTED_DOMAIN", "PASSWORD_FORM_WITH_BRAND", "TCKN_FORM_ON_UNTRUSTED_DOMAIN",
        "BRAND_CONTENT_MISMATCH", "SMS_CODE_FORM_ON_UNTRUSTED_DOMAIN", "FORM_ACTION_EXTERNAL", "FAKE_GOV_TR", "RTL_OVERRIDE", "DOUBLE_EXTENSION", "LURE_NAME_PROGRAM", "RISKY_FILE_TYPE", "CLIPBOARD_SWAP", "BRAND_PAGE_WITH_FORM", "SCAM_PAGE_TEXT",
        "EXFIL_KNOWN_ENDPOINT", "EXFIL_SENSITIVE_CROSS_DOMAIN", "EXFIL_CROSS_DOMAIN_POST",
        "VISUAL_CLONE_MATCH", "VISUAL_CLONE_LIKELY",
        "TLS_NEW_FREE_CERT_7D", "TLS_NEW_FREE_CERT_14D", "TLS_CERT_INVALID_OR_SELF_SIGNED",
    ];
    let v = Vault::embedded();
    for c in codes {
        assert!(v.reason_texts.contains_key(c), "metni eksik kod: {c}");
    }
}

#[test]
fn with_tranco_adds_domains() {
    let v = Vault::embedded().clone().with_tranco(vec!["example.org".to_string()]);
    assert!(v.tranco.contains("example.org"));
    assert!(Vault::embedded().tranco.is_empty());
}
