//! Dosya kalkanı: indirilen dosyanın yalnızca ADINA bakar (içerik okunmaz, hiçbir yere gönderilmez).
//! Yakaladıkları: belge kılığında program ("fatura.pdf.exe"), sağdan-sola karakter hilesi,
//! Türkçe tuzak adlı programlar ("e-Devlet_Tebligat.exe") ve meşru kullanımı nadir betik türleri.

use crate::scoring::VerdictKind;

#[derive(Debug, Clone, PartialEq)]
pub struct FileRisk {
    pub verdict: VerdictKind,
    pub reasons: Vec<String>,
}

/// Çift tıklanınca kod çalıştıran türler.
const PROGRAM: &[&str] = &[
    "exe", "scr", "com", "pif", "bat", "cmd", "js", "jse", "vbs", "vbe", "wsf", "wsh", "hta", "msi", "lnk", "ps1",
    "cpl", "jar", "iso", "img", "vhd", "vhdx", "appx", "msix", "reg", "chm",
];
/// Kullanıcının "belge/medya" sandığı türler.
const DOC_LIKE: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "rtf", "odt", "jpg", "jpeg", "png", "gif", "zip",
    "rar", "7z", "mp4", "mp3", "html", "htm", "xml", "csv",
];
/// İndirilenler klasöründe meşru olarak nadir görülen, saldırılarda sık kullanılan türler.
const RARELY_LEGIT: &[&str] = &[
    "scr", "pif", "com", "js", "jse", "vbs", "vbe", "wsf", "wsh", "hta", "lnk", "cpl", "chm", "iso", "img", "vhd",
    "vhdx", "reg",
];
/// Henüz inmekte olan dosyalar (bitince yeniden adlandırılır).
const PARTIAL: &[&str] = &["crdownload", "part", "partial", "tmp", "download", "opdownload"];
/// Sahte e-posta/SMS eklerinde sık görülen Türkçe tuzak kelimeler.
const LURES: &[&str] = &[
    "fatura", "dekont", "kargo", "edevlet", "tebligat", "icra", "ceza", "siparis", "odeme", "makbuz", "teklif",
    "sozlesme", "hgs", "ptt", "banka", "vergi", "sgk", "maas", "bordro", "borc",
];
/// Dosya adının görünen yönünü ters çeviren görünmez karakterler.
const BIDI_TRICKS: &[char] = &['\u{202E}', '\u{202D}', '\u{2066}', '\u{2067}', '\u{2068}'];

fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'ı' | 'İ' => 'i',
            'ş' | 'Ş' => 's',
            'ğ' | 'Ğ' => 'g',
            'ü' | 'Ü' => 'u',
            'ö' | 'Ö' => 'o',
            'ç' | 'Ç' => 'c',
            other => other,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

fn risk(verdict: VerdictKind, reason: String) -> Option<FileRisk> {
    Some(FileRisk { verdict, reasons: vec![reason] })
}

/// Dosya adını değerlendirir; risk yoksa `None`.
pub fn assess_file_name(name: &str) -> Option<FileRisk> {
    if name.chars().any(|c| BIDI_TRICKS.contains(&c)) {
        return risk(VerdictKind::Block, "RTL_OVERRIDE".into());
    }
    let lower = fold(name);
    let parts: Vec<&str> = lower.split('.').map(str::trim).collect();
    if parts.len() < 2 {
        return None;
    }
    let ext = parts[parts.len() - 1];
    if PARTIAL.contains(&ext) || !PROGRAM.contains(&ext) {
        return None;
    }
    if parts.len() >= 3 {
        let prev = parts[parts.len() - 2];
        if DOC_LIKE.contains(&prev) {
            return risk(VerdictKind::Block, format!("DOUBLE_EXTENSION:.{prev}.{ext}"));
        }
    }
    let base: String = parts[..parts.len() - 1].concat().chars().filter(|c| c.is_alphanumeric()).collect();
    if let Some(word) = LURES.iter().find(|w| base.contains(*w)) {
        return risk(VerdictKind::Block, format!("LURE_NAME_PROGRAM:{word}"));
    }
    if RARELY_LEGIT.contains(&ext) {
        return risk(VerdictKind::Warn, format!("RISKY_FILE_TYPE:.{ext}"));
    }
    None
}
