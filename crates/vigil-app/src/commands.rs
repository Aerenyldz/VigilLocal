//! Arayüzün çağırabildiği komutlar.

use crate::{engine, settings, shell, tunnel, view, Shared};
use tauri::{AppHandle, Manager, State};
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

#[tauri::command]
pub fn set_clipboard_guard(app: AppHandle, shared: State<'_, Shared>, enabled: bool) -> Result<bool, String> {
    shared.update_settings(|s| s.clipboard_guard = enabled)?;
    engine::refresh(&app);
    Ok(enabled)
}

#[tauri::command]
pub fn set_file_guard(app: AppHandle, shared: State<'_, Shared>, enabled: bool) -> Result<bool, String> {
    shared.update_settings(|s| s.file_guard = enabled)?;
    engine::refresh(&app);
    Ok(enabled)
}

/// "Bu siteye güveniyorum": kalkan tüneli bu alan adını artık engellemez.
#[tauri::command]
pub fn add_trusted(app: AppHandle, shared: State<'_, Shared>, domain: String) -> Result<Vec<String>, String> {
    let d = settings::normalize_domain(&domain).ok_or("Geçerli bir alan adı yaz (ör. ornek.com).")?;
    let s = shared.update_settings(|s| {
        if !s.trusted_domains.contains(&d) {
            s.trusted_domains.push(d.clone());
        }
    })?;
    tunnel::flush_dns_cache();
    engine::refresh(&app);
    Ok(s.trusted_domains)
}

#[tauri::command]
pub fn remove_trusted(app: AppHandle, shared: State<'_, Shared>, domain: String) -> Result<Vec<String>, String> {
    let s = shared.update_settings(|s| s.trusted_domains.retain(|x| *x != domain))?;
    tunnel::flush_dns_cache();
    engine::refresh(&app);
    Ok(s.trusted_domains)
}

/// Kalkan tünelini açar/kapatır. Windows yönetici izni (UAC) penceresi açılır; kullanıcı onaylamazsa hiçbir şey
/// değişmez. Uzun sürebileceği için arayüzü kilitlememek adına ayrı iş parçacığında çalışır.
#[tauri::command]
pub async fn set_tunnel(app: AppHandle, enabled: bool) -> Result<tunnel::TunnelStatus, String> {
    tauri::async_runtime::spawn_blocking(move || tunnel::set_enabled_elevated(enabled))
        .await
        .map_err(|e| e.to_string())??;
    engine::refresh(&app);
    Ok(app.state::<Shared>().tunnel.status())
}
