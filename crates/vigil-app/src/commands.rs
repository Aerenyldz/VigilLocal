//! Arayüzün çağırabildiği komutlar.

use crate::{engine, shell, view, Shared};
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn get_status(app: AppHandle) -> view::StatusView {
    engine::current_status(&app)
}

/// "Tamam, anladım": kırmızı mod hemen biter.
#[tauri::command]
pub fn acknowledge(app: AppHandle, shared: State<'_, Shared>) {
    shared.protection.lock().unwrap().acknowledge();
    engine::refresh(&app);
}

#[tauri::command]
pub fn get_popup(shared: State<'_, Shared>) -> Option<view::EventView> {
    shared.last_popup.lock().unwrap().clone()
}

#[tauri::command]
pub fn hide_popup(app: AppHandle) {
    shell::hide_popup(&app);
}

#[tauri::command]
pub fn open_main(app: AppHandle) {
    shell::hide_popup(&app);
    shell::show_main(&app);
}

#[tauri::command]
pub fn get_autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

/// Oturum açılınca başlatma. Yalnızca kullanıcı arayüzdeki anahtarı değiştirince çağrılır.
#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let m = app.autolaunch();
    let r = if enabled { m.enable() } else { m.disable() };
    r.map_err(|e| format!("Otomatik başlatma ayarlanamadı: {e}"))?;
    m.is_enabled().map_err(|e| e.to_string())
}
