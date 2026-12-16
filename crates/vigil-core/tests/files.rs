//! Dosya kalkanı: indirilen dosyanın ADINA bakarak tuzak tespiti (içerik okunmaz, hiçbir yere gönderilmez).
use vigil_core::files::assess_file_name;
use vigil_core::scoring::VerdictKind;

fn verdict(name: &str) -> Option<VerdictKind> {
    assess_file_name(name).map(|r| r.verdict)
}

#[test]
fn document_disguised_as_program_is_blocked() {
    let r = assess_file_name("Fatura_Aralik.pdf.exe").unwrap();
    assert_eq!(r.verdict, VerdictKind::Block);
    assert!(r.reasons.iter().any(|x| x == "DOUBLE_EXTENSION:.pdf.exe"));
    assert_eq!(verdict("dekont.PDF      .scr"), Some(VerdictKind::Block));
    assert_eq!(verdict("foto.jpg.lnk"), Some(VerdictKind::Block));
}

#[test]
fn right_to_left_override_trick_is_blocked() {
    // "fatura\u{202E}fdp.exe" ekranda "faturaexe.pdf" gibi görünür.
    assert_eq!(verdict("fatura\u{202E}fdp.exe"), Some(VerdictKind::Block));
}

#[test]
fn turkish_lure_name_with_program_is_blocked_but_plain_installers_are_fine() {
    assert_eq!(verdict("e-Devlet_Tebligat.exe"), Some(VerdictKind::Block));
    assert_eq!(verdict("kargo-takip-belgesi.msi"), Some(VerdictKind::Block));
    assert_eq!(verdict("ChromeSetup.exe"), None);
    assert_eq!(verdict("python-3.13.0-amd64.exe"), None);
}

#[test]
fn rarely_legit_script_types_warn() {
    assert_eq!(verdict("guncelleme.hta"), Some(VerdictKind::Warn));
    assert_eq!(verdict("resim.vbs"), Some(VerdictKind::Warn));
    assert_eq!(verdict("disk.iso"), Some(VerdictKind::Warn));
}

#[test]
fn ordinary_files_and_partial_downloads_are_ignored() {
    for n in ["rapor.pdf", "tatil.jpg", "proje.zip", "notlar.txt", "video.mp4.crdownload", "x.tmp", "dosya.exe.part"] {
        assert_eq!(verdict(n), None, "{n}");
    }
}
