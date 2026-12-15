// Release derlemesinde konsol (cmd) penceresi açılmaz.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod engine;
mod shell;
mod view;

use std::sync::{Arc, Mutex};
use tauri::WindowEvent;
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
}

/// Otomatik başlatmada pencere açılmadan tepsiye inmek için verilen argüman.
pub const HIDDEN_ARG: &str = "--hidden";

fn main() {
    let start_hidden = std::env::args().any(|a| a == HIDDEN_ARG);

    tauri::Builder::default()
        // İkinci kez açılırsa yeni kopya başlamaz; mevcut pencere öne gelir.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| shell::show_main(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![HIDDEN_ARG])))
        .manage(Shared {
            protection: Mutex::new(Protection::new()),
            vault: Arc::new(engine::load_vault()),
            engine_error: Mutex::new(None),
            last_popup: Mutex::new(None),
            last_mode: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::acknowledge,
            commands::get_popup,
            commands::hide_popup,
            commands::open_main,
            commands::get_autostart,
            commands::set_autostart,
        ])
        .setup(move |app| {
            shell::build_tray(app.handle())?;
            let main = shell::ensure_main(app.handle())?;
            if !start_hidden {
                main.show()?;
            }
            engine::start(app.handle().clone());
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
