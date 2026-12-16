//! Pencereler ve tepsi: ana pencere, köşedeki maskotlu pop-up, renk değiştiren tepsi simgesi.

use crate::{view::EventView, Shared};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use vigil_daemon::protection::Mode;

const TRAY_ID: &str = "vigil";
const POPUP_W: f64 = 400.0;
const POPUP_H: f64 = 136.0;

pub fn ensure_main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(w) = app.get_webview_window("main") {
        return Ok(w);
    }
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("VigilLocal")
        .inner_size(1120.0, 740.0)
        .min_inner_size(920.0, 620.0)
        .visible(false)
        .build()
}

pub fn show_main(app: &AppHandle) {
    if let Ok(w) = ensure_main(app) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "VigilLocal'ı aç", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Çıkış (korumayı kapat)", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(tray_icon(Mode::EngineDown)?)
        .tooltip("VigilLocal başlatılıyor…")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn tray_icon(mode: Mode) -> tauri::Result<Image<'static>> {
    let bytes: &'static [u8] = match mode {
        Mode::Safe => include_bytes!("../icons/tray-safe.png"),
        Mode::Threat => include_bytes!("../icons/tray-threat.png"),
        Mode::EngineDown => include_bytes!("../icons/tray-off.png"),
    };
    Image::from_bytes(bytes)
}

pub fn set_tray_mode(app: &AppHandle, mode: Mode) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Ok(icon) = tray_icon(mode) {
            let _ = tray.set_icon(Some(icon));
        }
        let tip = match mode {
            Mode::Safe => "VigilLocal — güvendesin",
            Mode::Threat => "VigilLocal — tehdit engellendi!",
            Mode::EngineDown => "VigilLocal — yerel motor çalışmıyor",
        };
        let _ = tray.set_tooltip(Some(tip));
    }
}

/// Ekranın sağ alt köşesinde, görev çubuğunun üstünde maskotlu uyarı.
pub fn show_popup(app: &AppHandle, ev: EventView) {
    *app.state::<Shared>().last_popup.lock().unwrap() = Some(ev.clone());
    let window = match app.get_webview_window("popup") {
        Some(w) => w,
        None => match WebviewWindowBuilder::new(app, "popup", WebviewUrl::App("popup.html".into()))
            .title("VigilLocal uyarısı")
            .inner_size(POPUP_W, POPUP_H)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            // Kullanıcının yazdığı uygulamadan klavye odağını çalmasın; butonlar tıklamayla yine çalışır.
            .focusable(false)
            .visible(false)
            .build()
        {
            Ok(w) => w,
            Err(_) => return,
        },
    };
    if let Ok(Some(m)) = window.primary_monitor() {
        let area = m.work_area();
        let scale = m.scale_factor();
        let (w, h) = ((POPUP_W * scale) as i32, (POPUP_H * scale) as i32);
        let margin = (16.0 * scale) as i32;
        let x = area.position.x + area.size.width as i32 - w - margin;
        let y = area.position.y + area.size.height as i32 - h - margin;
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
    let _ = window.emit("vigil://popup", &ev);
    let _ = window.show();
}

pub fn hide_popup(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("popup") {
        let _ = w.hide();
    }
}
