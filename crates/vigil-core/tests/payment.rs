//! Pano korsanı: kopyalanan IBAN / kripto adresi fark ettirmeden değiştirilirse yakala.
use vigil_core::payment::{find_payment_ids, mask, ClipperGuard, PaymentKind};

const IBAN_A: &str = "TR33 0006 1005 1978 6457 8413 26";
const IBAN_B: &str = "TR29 0006 4000 0011 2345 6789 01"; // geçerli sağlama, farklı hesap

#[test]
fn finds_valid_ibans_with_or_without_spaces_and_rejects_bad_checksums() {
    let ids = find_payment_ids(&format!("Alıcı: {IBAN_A} (Ahmet)"));
    assert_eq!(ids.len(), 1);
    assert_eq!(ids[0].kind, PaymentKind::Iban);
    assert_eq!(ids[0].value, "TR330006100519786457841326");
    assert!(find_payment_ids("TR330006100519786457841327").is_empty(), "sağlaması bozuk IBAN alınmamalı");
}

#[test]
fn finds_crypto_addresses() {
    assert_eq!(find_payment_ids("0x52908400098527886E0F7030069857D2E4169EE7")[0].kind, PaymentKind::Ethereum);
    assert_eq!(find_payment_ids("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq")[0].kind, PaymentKind::Bitcoin);
    assert_eq!(find_payment_ids("TJRyWwFs9wTFGZg3JbrVriFbNfCug5tDeC")[0].kind, PaymentKind::Tron);
    assert!(find_payment_ids("merhaba dünya 12345").is_empty());
}

#[test]
fn swap_within_two_seconds_is_detected() {
    let mut g = ClipperGuard::default();
    assert!(g.observe(IBAN_A, 1_000).is_none());
    let alert = g.observe(IBAN_B, 1_400).expect("değişim yakalanmalı");
    assert_eq!(alert.kind, PaymentKind::Iban);
    assert_eq!(alert.before, "TR330006100519786457841326");
    assert_eq!(alert.after, "TR290006400000112345678901");
}

#[test]
fn deliberate_second_copy_later_is_not_an_alarm() {
    let mut g = ClipperGuard::default();
    g.observe(IBAN_A, 1_000);
    assert!(g.observe(IBAN_B, 9_000).is_none(), "kullanıcının sonradan kopyaladığı ikinci IBAN alarm değil");
    assert!(g.observe(IBAN_B, 9_300).is_none(), "aynı değer tekrar kopyalandı");
}

#[test]
fn masking_hides_the_middle() {
    assert_eq!(mask("TR330006100519786457841326"), "TR33 •••• 1326");
}
