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
