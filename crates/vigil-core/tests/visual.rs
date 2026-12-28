use vigil_core::dom_rules::{analyze_dom, DomSignals};
use vigil_core::scoring::VerdictKind;
use vigil_core::visual::{hamming_distance, match_visual, parse_dhash_hex, similarity, VisualEntry};
use vigil_core::url_parse::parse_url;
use vigil_core::Vault;

fn vault_with_edevlet() -> Vault {
    let hash = parse_dhash_hex("ffffffffffffffff0000000000000000").unwrap();
    Vault::embedded().clone().with_visual_hashes(vec![VisualEntry {
        brand_id: "edevlet".into(),
        label: "synthetic-test".into(),
        hash,
    }])
}

fn flip_bits(mut h: [u8; 16], count: usize) -> String {
    for i in 0..count {
        h[i / 8] ^= 1 << (i % 8);
    }
    h.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn parses_and_validates_dhash_hex() {
    assert!(parse_dhash_hex("ffffffffffffffff0000000000000000").is_some());
    assert!(parse_dhash_hex("ABCD").is_none());
    assert!(parse_dhash_hex("zzzzzzzzzzzzzzzz0000000000000000").is_none());
    let bad = DomSignals { visual_dhash: Some("data:image/png;base64,abc".into()), ..Default::default() };
    assert!(bad.validate().is_err());
}

#[test]
fn hamming_thresholds_match_spec() {
    let v = vault_with_edevlet();
    let base = parse_dhash_hex("ffffffffffffffff0000000000000000").unwrap();
    let p_fake = parse_url("https://zuck-ornek.cc/giris").unwrap();

    // 12 bits difference -> similarity ~90.6% -> CRITICAL MATCH (BLOCK)
    let h12 = flip_bits(base, 12);
    let m12 = match_visual(&p_fake, &h12, &v).unwrap();
    assert!(m12.is_critical);
    assert_eq!(m12.distance, 12);
    assert!(similarity(12) >= 0.88);
    let r12 = analyze_dom(
        "https://zuck-ornek.cc/giris",
        &DomSignals { is_https: true, has_text_input: true, visual_dhash: Some(h12), ..Default::default() },
        &v,
    ).unwrap();
    assert_eq!(r12.verdict, VerdictKind::Block);
    assert!(r12.reasons.contains(&"VISUAL_CLONE_MATCH:edevlet".into()));

    // 20 bits difference -> similarity ~84.4% -> LIKELY (WARN)
    let h20 = flip_bits(base, 20);
    let m20 = match_visual(&p_fake, &h20, &v).unwrap();
    assert!(!m20.is_critical);
    assert_eq!(m20.distance, 20);
    let r20 = analyze_dom(
        "https://zuck-ornek.cc/giris",
        &DomSignals { is_https: true, has_text_input: true, visual_dhash: Some(h20), ..Default::default() },
        &v,
    ).unwrap();
    assert_eq!(r20.verdict, VerdictKind::Warn);
    assert!(r20.reasons.contains(&"VISUAL_CLONE_LIKELY:edevlet".into()));

    // 32 bits difference -> no match (ALLOW)
    let h32 = flip_bits(base, 32);
    assert!(match_visual(&p_fake, &h32, &v).is_none());
    assert_eq!(hamming_distance(&base, &parse_dhash_hex(&h32).unwrap()), 32);
}

#[test]
fn official_domain_is_never_flagged_as_clone() {
    let v = vault_with_edevlet();
    let p_real = parse_url("https://giris.turkiye.gov.tr/Giris/gir").unwrap();
    assert!(match_visual(&p_real, "ffffffffffffffff0000000000000000", &v).is_none());
}
