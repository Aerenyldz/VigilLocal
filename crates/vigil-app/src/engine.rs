//! Yerel motoru uygulamanın içinde başlatır ve olaylarını koruma durumuna işler.

use crate::{file_watch, shell, tunnel, view, Shared};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::broadcast::{self, error::RecvError};
use vigil_core::Vault;
use vigil_daemon::config::{Settings, LISTEN_ADDR};
use vigil_daemon::events::{now_ms, EngineEvent};
use vigil_daemon::{build_app_with_events, load_tranco, resolve_tranco_path};

/// Gömülü kural kasası + (varsa) Tranco listesi. Liste yalnızca mutlak `VIGIL_TRANCO_PATH`'ten ya da
/// uygulamanın veri klasöründen okunur. Çalışma anında ağ yok.
pub fn load_vault(data_dir: Option<&Path>) -> Vault {
    let tranco = resolve_tranco_path(std::env::var("VIGIL_TRANCO_PATH").ok(), data_dir)
        .map(|p| load_tranco(&p))
        .unwrap_or_default();
    Vault::embedded().clone().with_tranco(tranco)
}

pub fn start(app: AppHandle) {
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        let settings = Settings::from_env();
        let addr = SocketAddr::from((LISTEN_ADDR, settings.port));
        let (tx, mut rx) = broadcast::channel::<EngineEvent>(256);
        let shared = a.state::<Shared>();
        // Kalkan tüneli (127.0.0.2:53) motordan bağımsızdır: yerel motor adresi doluysa bile çalışır.
        tunnel::start(&shared.tunnel, Arc::clone(&shared.vault), tx.clone()).await;
        match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => {
                shared.protection.lock().unwrap().set_engine_up(true);
                let router = build_app_with_events(settings, Arc::clone(&shared.vault), Some(tx));
                let srv_app = a.clone();
                tauri::async_runtime::spawn(async move {
                    let result = axum::serve(listener, router).await;
                    // Sunucu beklenmedik biçimde durursa arayüz ve tepsi "motor kapalı"ya (gri) geçer.
                    let shared = srv_app.state::<Shared>();
                    shared.protection.lock().unwrap().set_engine_up(false);
                    *shared.engine_error.lock().unwrap() = Some(match result {
                        Ok(()) => "Yerel motor durdu. Uygulamayı yeniden başlat.".to_string(),
                        Err(e) => format!("Yerel motor hata verdi ve durdu: {e}. Uygulamayı yeniden başlat."),
                    });
                    refresh(&srv_app);
                });
            }
            Err(_) => {
                *shared.engine_error.lock().unwrap() = Some(format!(
                    "{addr} adresi başka bir program tarafından kullanılıyor. Terminalde çalışan eski bir VigilLocal motoru varsa kapatıp uygulamayı yeniden başlat."
                ));
                drop(tx);
            }
        }
        refresh(&a);
        drop(shared);
        loop {
            match rx.recv().await {
                Ok(ev) => handle_event(&a, ev),
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            }
        }
    });

    // Kırmızı modun süresi dolunca arayüz kendiliğinden yeşile döner.
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            refresh(&app);
        }
    });
}

pub fn handle_event(app: &AppHandle, ev: EngineEvent) {
    let shared = app.state::<Shared>();
    let popup = shared.protection.lock().unwrap().on_event(&ev, now_ms());
    if let Some(t) = popup {
        shell::show_popup(app, view::event_view(&t, &shared.vault));
    }
    refresh(app);
}

/// Güncel durumu tüm pencerelere yayınlar; mod değiştiyse tepsi simgesini günceller.
pub fn refresh(app: &AppHandle) {
    let status = current_status(app);
    let shared = app.state::<Shared>();
    let mut last = shared.last_mode.lock().unwrap();
    if *last != Some(status.mode) {
        *last = Some(status.mode);
        shell::set_tray_mode(app, status.mode);
    }
    drop(last);
    let _ = app.emit("vigil://status", &status);
}

pub fn current_status(app: &AppHandle) -> view::StatusView {
    let shared = app.state::<Shared>();
    let snap = shared.protection.lock().unwrap().snapshot(now_ms());
    let err = shared.engine_error.lock().unwrap().clone();
    let prefs = shared.settings.lock().unwrap().clone();
    let shields = view::ShieldsView {
        browser_connected: view::browser_connected(snap.browser_last_ms),
        browser_last_ms: snap.browser_last_ms,
        clipboard: prefs.clipboard_guard,
        files: prefs.file_guard,
        files_dir: file_watch::watched_dir().map(|d| d.display().to_string()),
        tunnel: shared.tunnel.status(),
        trusted_domains: prefs.trusted_domains,
    };
    view::status_view(&snap, err, &shared.vault, shields)
}
