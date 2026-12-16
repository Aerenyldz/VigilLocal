//! Dosya kalkanı: İndirilenler klasörüne gelen dosyaların ADINA bakar (içerik okunmaz). "fatura.pdf.exe" gibi
//! belge kılığındaki programlar, ters çevirme hilesi ve Türkçe tuzak adlı programlar için uyarır.

use crate::{engine, Shared};
use notify::event::ModifyKind;
use notify::{EventKind, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use vigil_core::files::assess_file_name;
use vigil_daemon::events::{file_event, now_ms};

pub fn watched_dir() -> Option<PathBuf> {
    dirs::download_dir()
}

pub fn start(app: AppHandle) {
    let Some(dir) = watched_dir() else { return };
    let _ = std::thread::Builder::new().name("vigil-dosya".into()).spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        let Ok(mut watcher) = notify::recommended_watcher(tx) else { return };
        if watcher.watch(&dir, RecursiveMode::NonRecursive).is_err() {
            return;
        }
        let mut seen: HashMap<String, Instant> = HashMap::new();
        for res in rx {
            let Ok(event) = res else { continue };
            if !matches!(event.kind, EventKind::Create(_) | EventKind::Modify(ModifyKind::Name(_))) {
                continue;
            }
            if !app.state::<Shared>().settings.lock().unwrap().file_guard {
                continue;
            }
            for path in &event.paths {
                if !path.is_file() {
                    continue; // yeniden adlandırmanın "eski ad" tarafı ya da klasör
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
                if seen.get(name).is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
                    continue;
                }
                if let Some(risk) = assess_file_name(name) {
                    seen.insert(name.to_string(), Instant::now());
                    engine::handle_event(&app, file_event(name, &risk, now_ms()));
                }
            }
            seen.retain(|_, t| t.elapsed() < Duration::from_secs(300));
        }
        drop(watcher);
    });
}
