//! Kullanıcı ayarları: uygulamanın veri klasöründe küçük bir JSON dosyası. Kişisel veri içermez.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Herhangi bir uygulamada kopyalanan linkleri kontrol et.
    pub clipboard_guard: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings { clipboard_guard: true }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_missing_or_broken_and_round_trips() {
        let dir = std::env::temp_dir().join(format!("vigil-settings-{}", std::process::id()));
        let path = settings_path(Some(&dir)).unwrap();
        assert!(load(Some(&path)).clipboard_guard, "varsayılan açık olmalı");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, "{bozuk json").unwrap();
        assert!(load(Some(&path)).clipboard_guard);
        save(Some(&path), &AppSettings { clipboard_guard: false }).unwrap();
        assert!(!load(Some(&path)).clipboard_guard);
        std::fs::remove_dir_all(&dir).ok();
    }
}
