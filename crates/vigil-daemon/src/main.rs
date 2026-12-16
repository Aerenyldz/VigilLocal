use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use vigil_core::Vault;
use vigil_daemon::config::{Settings, LISTEN_ADDR};
use vigil_daemon::{build_app, load_tranco, resolve_tranco_path};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().with_target(false).init();
    let settings = Settings::from_env();
    // Geliştirici motoru: listeyi repodaki brand-vault/tranco klasöründen (derleme anındaki mutlak yol) okur.
    let repo_tranco = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../brand-vault/tranco"));
    let tranco = resolve_tranco_path(std::env::var("VIGIL_TRANCO_PATH").ok(), Some(&repo_tranco))
        .map(|p| load_tranco(&p))
        .unwrap_or_default();
    tracing::info!(tranco_domains = tranco.len(), "kural kasası yüklendi");
    let vault = Arc::new(Vault::embedded().clone().with_tranco(tranco));
    let addr = SocketAddr::from((LISTEN_ADDR, settings.port));
    let app = build_app(settings, vault);
    let listener = tokio::net::TcpListener::bind(addr).await.expect("127.0.0.1 portu açılamadı");
    tracing::info!(%addr, "VigilLocal yerel motor dinliyor");
    axum::serve(listener, app).await.expect("sunucu hatası");
}
