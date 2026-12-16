//! Pano kalkanı: herhangi bir uygulamada (WhatsApp, Telegram, e-posta, telefondan gelen SMS…) kopyalanan link,
//! açılmadan önce analiz edilir; kopyalanan IBAN/kripto adresi fark ettirmeden değiştirilirse (pano korsanı)
//! alarm verilir. Windows'un "pano değişti" bildirimi dinlenir (yoklama yok, hızlı değişimler kaçmaz).
//! Pano metni hiçbir yere yazılmaz.

use crate::{engine, Shared};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Manager};
use vigil_daemon::clipboard::ClipboardShield;
use vigil_daemon::events::now_ms;

static APP: OnceLock<AppHandle> = OnceLock::new();
static SHIELD: Mutex<Option<ClipboardShield>> = Mutex::new(None);

fn on_clipboard_change() {
    let Some(app) = APP.get() else { return };
    let shared = app.state::<Shared>();
    if !shared.settings.lock().unwrap().clipboard_guard {
        return;
    }
    // Pano başka bir uygulama tarafından kısa süre kilitli olabilir: birkaç kez dene.
    let mut text = None;
    for _ in 0..5 {
        if let Some(t) = arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok()) {
            text = Some(t);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let Some(text) = text else { return };
    let events = SHIELD.lock().unwrap().get_or_insert_with(ClipboardShield::default).on_change(&text, &shared.vault, now_ms());
    drop(text);
    for ev in events {
        engine::handle_event(app, ev);
    }
}

#[cfg(windows)]
pub fn start(app: AppHandle) {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::DataExchange::AddClipboardFormatListener;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, TranslateMessage, HWND_MESSAGE,
        MSG, WM_CLIPBOARDUPDATE, WNDCLASSW,
    };

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_CLIPBOARDUPDATE {
            on_clipboard_change();
            return 0;
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    let _ = APP.set(app);
    let _ = std::thread::Builder::new().name("vigil-pano".into()).spawn(|| unsafe {
        let class: Vec<u16> = "VigilLocalPanoDinleyici\0".encode_utf16().collect();
        let hinstance = GetModuleHandleW(std::ptr::null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = hinstance;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() || AddClipboardFormatListener(hwnd) == 0 {
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

#[cfg(not(windows))]
pub fn start(_app: AppHandle) {}
