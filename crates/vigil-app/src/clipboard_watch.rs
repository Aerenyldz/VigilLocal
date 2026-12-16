//! Pano kalkanı: herhangi bir uygulamada (WhatsApp, Telegram, e-posta, telefondan gelen SMS…) bir link
//! kopyalandığında, link açılmadan önce analiz edilir. Pano yalnızca DEĞİŞTİĞİNDE bir kez okunur
//! (Windows'un pano sıra numarasıyla anlaşılır); metin hiçbir yere yazılmaz.

use crate::{engine, Shared};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use vigil_daemon::clipboard::scan_text;
use vigil_daemon::events::now_ms;

const POLL: Duration = Duration::from_millis(700);

#[cfg(windows)]
fn sequence_number() -> u32 {
    // Panoyu açmadan, yalnızca "değişti mi" bilgisini veren ucuz çağrı.
    unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

#[cfg(not(windows))]
fn sequence_number() -> u32 {
    0
}

pub fn start(app: AppHandle) {
    std::thread::Builder::new()
        .name("vigil-pano".into())
        .spawn(move || {
            // Uygulama açılmadan önce panoda olan metin taranmaz; yalnızca bundan sonraki kopyalamalar.
            let mut last = sequence_number();
            let mut clipboard = arboard::Clipboard::new().ok();
            loop {
                std::thread::sleep(POLL);
                let current = sequence_number();
                if current == last {
                    continue;
                }
                last = current;
                let shared = app.state::<Shared>();
                if !shared.clipboard_guard.load(Ordering::Relaxed) {
                    continue;
                }
                if clipboard.is_none() {
                    clipboard = arboard::Clipboard::new().ok();
                }
                let Some(text) = clipboard.as_mut().and_then(|c| c.get_text().ok()) else { continue };
                let events = scan_text(&text, &shared.vault, now_ms());
                drop(text);
                for ev in events {
                    engine::handle_event(&app, ev);
                }
            }
        })
        .expect("pano izleyicisi başlatılamadı");
}
