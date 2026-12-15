use vigil_core::reasons::render_reasons;
use vigil_core::Vault;

#[test]
fn renders_turkish_lines_with_brand_names_max_three() {
    let lines = render_reasons(
        &["BRAND_IMPERSONATION:hgs".into(), "SUSPICIOUS_TLD:.xyz".into(), "SCAM_KEYWORD:borc".into(), "IDN_DOMAIN".into()],
        "hgs-borc-sorgu.xyz",
        Vault::embedded(),
    );
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], "Bu site (hgs-borc-sorgu.xyz) resmi HGS adresi değildir.");
    assert!(lines[1].contains("'.xyz'"));
}

#[test]
fn skips_allowlisted_and_unknown_codes() {
    let lines = render_reasons(&["ALLOWLISTED:tr_official".into(), "BILINMEYEN".into()], "a.com", Vault::embedded());
    assert!(lines.is_empty());
}
