//! Pano kalkanı: kopyalanan metindeki linkler analiz edilir; metnin kendisi hiçbir yere yazılmaz.
use vigil_core::scoring::VerdictKind;
use vigil_core::Vault;
use vigil_daemon::clipboard::scan_text;
use vigil_daemon::events::{CheckKind, EngineEvent};

#[test]
fn scam_sms_link_produces_block_event_of_kind_clipboard() {
    let evs = scan_text("Kargonuz bekliyor: ptt-kargo-odeme.xyz/takip ücreti ödeyin", Vault::embedded(), 1000);
    assert!(matches!(evs[0], EngineEvent::Checked { .. }));
    match &evs[1] {
        EngineEvent::Threat(t) => {
            assert_eq!(t.verdict, VerdictKind::Block);
            assert_eq!(t.kind, CheckKind::Clipboard);
            assert_eq!(t.host, "ptt-kargo-odeme.xyz");
        }
        other => panic!("{other:?}"),
    }
    let json = serde_json::to_string(&evs).unwrap();
    assert!(!json.contains("Kargonuz") && !json.contains("ücreti"), "pano metni olaya sızdı: {json}");
}

#[test]
fn safe_link_is_only_counted() {
    let evs = scan_text("https://www.turkiye.gov.tr/", Vault::embedded(), 1000);
    assert_eq!(evs.len(), 1);
    assert!(matches!(evs[0], EngineEvent::Checked { .. }));
}

#[test]
fn text_without_links_produces_nothing() {
    assert!(scan_text("şifrem: Gizli123! not: yarın ara", Vault::embedded(), 1000).is_empty());
}

use vigil_daemon::clipboard::ClipboardShield;
use vigil_daemon::events::file_event;

#[test]
fn clipboard_shield_flags_iban_swap_as_block_with_masked_numbers() {
    let mut shield = ClipboardShield::default();
    assert!(shield.on_change("TR33 0006 1005 1978 6457 8413 26", Vault::embedded(), 1_000).is_empty());
    let evs = shield.on_change("TR29 0006 4000 0011 2345 6789 01", Vault::embedded(), 1_300);
    let threat = evs.iter().find_map(|e| match e { EngineEvent::Threat(t) => Some(t.clone()), _ => None }).expect("alarm");
    assert_eq!(threat.verdict, VerdictKind::Block);
    assert_eq!(threat.kind, CheckKind::Clipper);
    assert_eq!(threat.reasons, vec!["CLIPBOARD_SWAP:IBAN"]);
    assert_eq!(threat.host, "TR33 •••• 1326 → TR29 •••• 8901");
    let json = serde_json::to_string(&evs).unwrap();
    assert!(!json.contains("0006100519786457"), "tam IBAN olaya yazılmamalı: {json}");
}

#[test]
fn clipboard_shield_still_checks_links() {
    let mut shield = ClipboardShield::default();
    let evs = shield.on_change("ptt-kargo-odeme.xyz/takip", Vault::embedded(), 1_000);
    assert!(evs.iter().any(|e| matches!(e, EngineEvent::Threat(t) if t.kind == CheckKind::Clipboard)));
}

#[test]
fn file_event_carries_name_reasons_and_kind() {
    let risk = vigil_core::files::assess_file_name("Fatura.pdf.exe").unwrap();
    match file_event("Fatura.pdf.exe", &risk, 5) {
        EngineEvent::Threat(t) => {
            assert_eq!(t.kind, CheckKind::File);
            assert_eq!(t.host, "Fatura.pdf.exe");
            assert_eq!(t.verdict, VerdictKind::Block);
            assert_eq!(t.reasons, vec!["DOUBLE_EXTENSION:.pdf.exe"]);
        }
        other => panic!("{other:?}"),
    }
}
