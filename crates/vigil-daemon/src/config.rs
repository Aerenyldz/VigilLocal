//! Çalışma ayarları. Dinleme adresi koda sabittir (127.0.0.1) ve değiştirilemez.

pub const LISTEN_ADDR: [u8; 4] = [127, 0, 0, 1];
pub const DEFAULT_PORT: u16 = 8765;
pub const MAX_BODY_BYTES: usize = 16 * 1024;
pub const MAX_URL_LEN: usize = 4096;

#[derive(Debug, Clone)]
pub struct Settings {
    pub port: u16,
    pub allowed_extension_ids: Vec<String>,
    pub dev_allow_no_origin: bool,
    pub debug_log_urls: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { port: DEFAULT_PORT, allowed_extension_ids: vec![], dev_allow_no_origin: false, debug_log_urls: false }
    }
}

fn flag(name: &str) -> bool {
    std::env::var(name).map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false)
}

impl Settings {
    pub fn from_env() -> Settings {
        let port = std::env::var("VIGIL_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT);
        let allowed_extension_ids = std::env::var("VIGIL_ALLOWED_EXTENSION_IDS")
            .map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
            .unwrap_or_default();
        Settings {
            port,
            allowed_extension_ids,
            dev_allow_no_origin: flag("VIGIL_DEV_ALLOW_NO_ORIGIN"),
            debug_log_urls: flag("VIGIL_DEBUG_LOG_URLS"),
        }
    }
}
