//! Kullanıcı ayarları: uygulamanın veri klasöründe küçük bir JSON dosyası. Kişisel veri içermez
//! (güvenilir siteler yalnızca alan adı olarak saklanır).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppSettings {
    /// Herhangi bir uygulamada kopyalanan linkleri ve IBAN/kripto adresi değişimini kontrol et.
    pub clipboard_guard: bool,
    /// İndirilenler klasörüne gelen tehlikeli dosyaları kontrol et.
    pub file_guard: bool,
    /// Kullanıcının "bu siteye güveniyorum" dediği kayıtlı alan adları (kalkan tüneli bunları engellemez).
    pub trusted_domains: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings { clipboard_guard: true, file_guard: true, trusted_domains: vec![] }
    }
}

pub fn settings_path(data_dir: Option<&Path>) -> Option<PathBuf> {
    data_dir.map(|d| d.join("settings.json"))
}

pub fn load(path: Option<&Path>) -> AppSettings {
    path.and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: Option<&Path>, s: &AppSettings) -> Result<(), String> {
    let p = path.ok_or("Ayar klasörü bulunamadı")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(p, serde_json::to_string_pretty(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Kullanıcının yazdığı alan adını sadeleştirir: "https://WWW.Ornek.com/x" → "ornek.com" değil, kayıtlı domain
/// çekirdekte hesaplanır; burada yalnızca şema, yol ve boşluk atılır.
pub fn normalize_domain(input: &str) -> Option<String> {
    let s = input.trim().to_lowercase();
    let s = s.split("://").last()?;
    let host = s.split(['/', '?', '#', ':']).next()?.trim_end_matches('.');
    let host = host.strip_prefix("www.").unwrap_or(host);
    (host.contains('.') && host.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-')).then(|| host.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_missing_or_broken_and_round_trips() {
        let dir = std::env::temp_dir().join(format!("vigil-settings-{}", std::process::id()));
        let path = settings_path(Some(&dir)).unwrap();
        let d = load(Some(&path));
        assert!(d.clipboard_guard && d.file_guard && d.trusted_domains.is_empty());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, "{bozuk json").unwrap();
        assert_eq!(load(Some(&path)), AppSettings::default());
        std::fs::write(&path, r#"{"clipboard_guard": false}"#).unwrap();
        let old = load(Some(&path));
        assert!(!old.clipboard_guard && old.file_guard, "eski dosyada olmayan ayar varsayılan olmalı");
        let s = AppSettings { clipboard_guard: false, file_guard: false, trusted_domains: vec!["ornek.com".into()] };
        save(Some(&path), &s).unwrap();
        assert_eq!(load(Some(&path)), s);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn normalizes_user_typed_domains() {
        assert_eq!(normalize_domain(" https://WWW.Kucukdukkan.com/odeme?x=1 "), Some("kucukdukkan.com".into()));
        assert_eq!(normalize_domain("ornek.com.tr:8080"), Some("ornek.com.tr".into()));
        assert_eq!(normalize_domain("merhaba"), None);
        assert_eq!(normalize_domain("<script>.com"), None);
    }
}
