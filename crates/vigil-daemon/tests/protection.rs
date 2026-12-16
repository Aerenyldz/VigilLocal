//! Uygulamanın güvende / tehdit / motor kapalı durum mantığı.
use vigil_core::scoring::VerdictKind;
use vigil_daemon::events::{CheckKind, EngineEvent, ThreatEvent};
use vigil_daemon::protection::{Mode, Protection, THREAT_HOLD_MS};

const T0: u64 = 1_800_000_000_000;

fn threat(host: &str, verdict: VerdictKind, at_ms: u64) -> EngineEvent {
    EngineEvent::Threat(ThreatEvent {
        at_ms,
        host: host.into(),
        registrable_domain: host.into(),
        verdict,
        score: if verdict == VerdictKind::Block { 0.69 } else { 0.45 },
        reasons: vec!["BRAND_IMPERSONATION:ptt".into()],
        matched_brand: Some("ptt".into()),
        kind: CheckKind::Url,
    })
}

#[test]
fn starts_safe_and_counts_checks_in_last_24h() {
    let mut p = Protection::new();
    p.set_engine_up(true);
    for i in 0..3 {
        p.on_event(&EngineEvent::Checked { at_ms: T0 + i, kind: CheckKind::Url }, T0 + i);
    }
    p.on_event(&EngineEvent::Checked { at_ms: T0 - 25 * 3_600_000, kind: CheckKind::Url }, T0);
    let s = p.snapshot(T0 + 10);
    assert_eq!(s.mode, Mode::Safe);
    assert_eq!(s.checked_24h, 3);
}

#[test]
fn block_turns_red_for_two_minutes_and_asks_for_popup() {
    let mut p = Protection::new();
    p.set_engine_up(true);
    let popup = p.on_event(&threat("ptt-odeme-tr.xyz", VerdictKind::Block, T0), T0);
    assert_eq!(popup.expect("pop-up gerekli").host, "ptt-odeme-tr.xyz");
    assert_eq!(p.snapshot(T0 + 1).mode, Mode::Threat);
    assert_eq!(p.snapshot(T0 + THREAT_HOLD_MS - 1).mode, Mode::Threat);
    assert_eq!(p.snapshot(T0 + THREAT_HOLD_MS + 1).mode, Mode::Safe);
    assert_eq!(p.snapshot(T0 + 1).blocked_7d, 1);
}

#[test]
fn acknowledge_returns_to_safe_immediately() {
    let mut p = Protection::new();
    p.set_engine_up(true);
    p.on_event(&threat("a.xyz", VerdictKind::Block, T0), T0);
    p.acknowledge();
    assert_eq!(p.snapshot(T0 + 5).mode, Mode::Safe);
}

#[test]
fn warn_is_listed_but_silent() {
    let mut p = Protection::new();
    p.set_engine_up(true);
    assert!(p.on_event(&threat("kucuk.com", VerdictKind::Warn, T0), T0).is_none());
    let s = p.snapshot(T0 + 1);
    assert_eq!(s.mode, Mode::Safe);
    assert_eq!(s.recent.len(), 1);
    assert_eq!(s.blocked_7d, 0);
}

#[test]
fn same_domain_popup_suppressed_for_60s() {
    let mut p = Protection::new();
    p.set_engine_up(true);
    assert!(p.on_event(&threat("a.xyz", VerdictKind::Block, T0), T0).is_some());
    assert!(p.on_event(&threat("a.xyz", VerdictKind::Block, T0 + 30_000), T0 + 30_000).is_none());
    assert!(p.on_event(&threat("b.xyz", VerdictKind::Block, T0 + 31_000), T0 + 31_000).is_some());
    assert!(p.on_event(&threat("a.xyz", VerdictKind::Block, T0 + 61_000), T0 + 61_000).is_some());
}

#[test]
fn engine_down_overrides_everything() {
    let mut p = Protection::new();
    p.on_event(&threat("a.xyz", VerdictKind::Block, T0), T0);
    assert_eq!(p.snapshot(T0 + 1).mode, Mode::EngineDown);
    p.set_engine_up(true);
    assert_eq!(p.snapshot(T0 + 1).mode, Mode::Threat);
}

#[test]
fn keeps_at_most_50_recent_events_newest_first_and_old_blocks_expire() {
    let mut p = Protection::new();
    p.set_engine_up(true);
    for i in 0..60u64 {
        p.on_event(&threat(&format!("s{i}.xyz"), VerdictKind::Block, T0 + i), T0 + i);
    }
    let s = p.snapshot(T0 + 100);
    assert_eq!(s.recent.len(), 50);
    assert_eq!(s.recent[0].host, "s59.xyz");
    let eight_days = 8 * 24 * 3_600_000;
    assert_eq!(p.snapshot(T0 + eight_days).blocked_7d, 0);
}

#[test]
fn repeated_threat_for_same_domain_is_one_incident() {
    let mut p = Protection::new();
    p.set_engine_up(true);
    p.on_event(&threat("a.xyz", VerdictKind::Block, T0), T0);
    assert!(p.on_event(&threat("a.xyz", VerdictKind::Block, T0 + 5_000), T0 + 5_000).is_none());
    let s = p.snapshot(T0 + 5_001);
    assert_eq!(s.recent.len(), 1, "aynı ziyaret iki kez listelenmemeli");
    assert_eq!(s.blocked_7d, 1, "aynı ziyaret iki kez sayılmamalı");
    // Tekrar, kırmızı modu yine de uzatır.
    assert_eq!(p.snapshot(T0 + 5_000 + THREAT_HOLD_MS - 1).mode, Mode::Threat);
    // Bekleme süresi geçtikten sonra aynı site yeni bir olaydır.
    p.on_event(&threat("a.xyz", VerdictKind::Block, T0 + 61_000), T0 + 61_000);
    assert_eq!(p.snapshot(T0 + 61_001).blocked_7d, 2);
}

#[test]
fn repeated_warn_is_listed_once_but_escalation_to_block_is_listed() {
    let mut p = Protection::new();
    p.set_engine_up(true);
    for i in 0..5 {
        p.on_event(&threat("kucuk.com", VerdictKind::Warn, T0 + i * 1000), T0 + i * 1000);
    }
    assert_eq!(p.snapshot(T0 + 6_000).recent.len(), 1);
    assert!(p.on_event(&threat("kucuk.com", VerdictKind::Block, T0 + 7_000), T0 + 7_000).is_some());
    assert_eq!(p.snapshot(T0 + 7_001).recent.len(), 2);
}

#[test]
fn remembers_when_the_browser_extension_last_checked_something() {
    let mut p = Protection::new();
    p.set_engine_up(true);
    p.on_event(&EngineEvent::Checked { at_ms: T0, kind: CheckKind::Clipboard }, T0);
    assert_eq!(p.snapshot(T0).browser_last_ms, 0, "pano kontrolü tarayıcı sayılmaz");
    p.on_event(&EngineEvent::Checked { at_ms: T0 + 5, kind: CheckKind::Url }, T0 + 5);
    assert_eq!(p.snapshot(T0 + 6).browser_last_ms, T0 + 5);
}
