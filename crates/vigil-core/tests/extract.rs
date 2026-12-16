//! Serbest metinden (SMS, WhatsApp mesajı, e-posta) link çıkarma.
use vigil_core::extract::extract_links;

#[test]
fn finds_bare_domain_links_in_scam_sms() {
    let sms = "HGS borcunuz bulunmaktadır. Ceza almamak için hgs-borc-sorgu.xyz/odeme adresinden ödeyiniz.";
    assert_eq!(extract_links(sms), vec!["http://hgs-borc-sorgu.xyz/odeme"]);
}

#[test]
fn keeps_scheme_links_and_www_and_strips_trailing_punctuation() {
    let t = "Bak: https://ptt-odeme-tr.xyz/a?b=1, ve www.google.com. (https://bit.ly/x)";
    assert_eq!(extract_links(t), vec!["https://ptt-odeme-tr.xyz/a?b=1", "http://www.google.com", "https://bit.ly/x"]);
}

#[test]
fn ignores_emails_versions_numbers_and_plain_words() {
    assert!(extract_links("ali@gmail.com adresine yaz, sürüm 1.2.3, tutar 10.50 TL, merhaba").is_empty());
}

#[test]
fn deduplicates_and_caps_at_ten() {
    let many: String = (0..30).map(|i| format!("site{i}.xyz ")).collect();
    assert_eq!(extract_links(&many).len(), 10);
    assert_eq!(extract_links("a.xyz a.xyz https://a.xyz"), vec!["http://a.xyz", "https://a.xyz"]);
}

#[test]
fn handles_turkish_idn_and_huge_text() {
    assert_eq!(extract_links("türkiye-destek.com/giris"), vec!["http://türkiye-destek.com/giris"]);
    let huge = "x".repeat(200_000) + " ptt-odeme.xyz";
    assert!(extract_links(&huge).len() <= 10); // çökmeden, sınırlı sürede döner
}
