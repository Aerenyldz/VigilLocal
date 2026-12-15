//! Yerel motoru uygulamanın içinde başlatır ve olaylarını koruma durumuna işler.

use crate::{shell, view, Shared};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::broadcast::{self, error::RecvError};
use vigil_core::Vault;
use vigil_daemon::config::{Settings, LISTEN_ADDR};
use vigil_daemon::events::{now_ms, EngineEvent};
use vigil_daemon::{build_app_with_events, load_tranco};

/// Gömülü kural kasası + (varsa) Tranco listesi. Çalışma anında ağ yok.
pub fn load_vault() -> Vault {
    let path = std::env::var("VIGIL_TRANCO_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("brand-vault/tranco/tranco_top100k.txt"));
    Vault::embedded().clone().with_tranco(load_tranco(&path))
}

pub fn start(app: AppHandle) {
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        let settings = Settings::from_env();
        let addr = SocketAddr::from((LISTEN_ADDR, settings.port));
        let (tx, mut rx) = broadcast::channel::<EngineEvent>(256);
        let shared = a.state::<Shared>();
        match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => {
                shared.protection.lock().unwrap().set_engine_up(true);
                let router = build_app_with_events(settings, Arc::clone(&shared.vault), Some(tx));
                tauri::async_runtime::spawn(async move {
                    let _ = axum::serve(listener, router).await;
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

fn handle_event(app: &AppHandle, ev: EngineEvent) {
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
    view::status_view(&snap, err, &shared.vault)
}
