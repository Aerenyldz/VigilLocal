use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use vigil_core::Vault;
use vigil_daemon::config::{Settings, LISTEN_ADDR};
use vigil_daemon::{build_app, load_tranco};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().with_target(false).init();
    let settings = Settings::from_env();
    let tranco_path = std::env::var("VIGIL_TRANCO_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("brand-vault/tranco/tranco_top100k.txt"));
    let tranco = load_tranco(&tranco_path);
    tracing::info!(tranco_domains = tranco.len(), "kural kasası yüklendi");
    let vault = Arc::new(Vault::embedded().clone().with_tranco(tranco));
    let addr = SocketAddr::from((LISTEN_ADDR, settings.port));
    let app = build_app(settings, vault);
    let listener = tokio::net::TcpListener::bind(addr).await.expect("127.0.0.1 portu açılamadı");
    tracing::info!(%addr, "VigilLocal yerel motor dinliyor");
    axum::serve(listener, app).await.expect("sunucu hatası");
}
