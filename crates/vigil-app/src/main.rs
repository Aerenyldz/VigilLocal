// Release derlemesinde konsol (cmd) penceresi açılmaz.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clipboard_watch;
mod commands;
mod engine;
mod file_watch;
mod settings;
mod shell;
mod tunnel;
mod view;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use tauri::{Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use vigil_core::Vault;
use vigil_daemon::protection::{Mode, Protection};

/// Uygulama genelinde paylaşılan durum.
pub struct Shared {
    pub protection: Mutex<Protection>,
    pub vault: Arc<Vault>,
    pub engine_error: Mutex<Option<String>>,
    pub last_popup: Mutex<Option<view::EventView>>,
    pub last_mode: Mutex<Option<Mode>>,
    pub settings: Mutex<settings::AppSettings>,
    pub settings_path: Option<PathBuf>,
    pub tunnel: tunnel::Tunnel,
}

impl Shared {
    /// Ayarı değiştirir, diske yazar ve güvenilir site listesini kalkan tüneline yansıtır.
    pub fn update_settings(&self, f: impl FnOnce(&mut settings::AppSettings)) -> Result<settings::AppSettings, String> {
        let mut s = self.settings.lock().unwrap();
        let mut next = s.clone();
        f(&mut next);
        settings::save(self.settings_path.as_deref(), &next)?;
        *self.tunnel.exceptions.write().unwrap() = next.trusted_domains.iter().cloned().collect();
        *s = next.clone();
        Ok(next)
    }
}

/// Otomatik başlatmada pencere açılmadan tepsiye inmek için verilen argüman.
pub const HIDDEN_ARG: &str = "--hidden";

fn main() {
    let start_hidden = std::env::args().any(|a| a == HIDDEN_ARG);

    tauri::Builder::default()
        // İkinci kez açılırsa yeni kopya başlamaz; mevcut pencere öne gelir.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| shell::show_main(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![HIDDEN_ARG])))
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::acknowledge,
            commands::get_popup,
            commands::hide_popup,
            commands::open_main,
            commands::get_autostart,
            commands::set_autostart,
            commands::set_clipboard_guard,
            commands::set_file_guard,
            commands::add_trusted,
            commands::remove_trusted,
            commands::set_tunnel,
        ])
        .setup(move |app| {
            // Ayarlar ve güvenilir site listesi yalnızca uygulamanın kendi veri klasöründen okunur.
            let data_dir = app.path().app_local_data_dir().ok();
            let settings_path = settings::settings_path(data_dir.as_deref());
            let prefs = settings::load(settings_path.as_deref());
            let tunnel = tunnel::Tunnel {
                exceptions: Arc::new(RwLock::new(prefs.trusted_domains.iter().cloned().collect())),
                ..Default::default()
            };
            app.manage(Shared {
                protection: Mutex::new(Protection::new()),
                vault: Arc::new(engine::load_vault(data_dir.as_deref())),
                engine_error: Mutex::new(None),
                last_popup: Mutex::new(None),
                last_mode: Mutex::new(None),
                settings: Mutex::new(prefs),
                settings_path,
                tunnel,
            });
            shell::build_tray(app.handle())?;
            let main = shell::ensure_main(app.handle())?;
            if !start_hidden {
                main.show()?;
            }
            engine::start(app.handle().clone());
            clipboard_watch::start(app.handle().clone());
            file_watch::start(app.handle().clone());
            Ok(())
        })
        // Ana pencerenin kapatma tuşu uygulamayı kapatmaz: tepsiye gizler, koruma sürer.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("VigilLocal başlatılamadı");
}
