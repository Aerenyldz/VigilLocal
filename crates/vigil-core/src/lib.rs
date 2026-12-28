//! VigilLocal analiz çekirdeği. Ağ, dosya sistemi ve saat bağımlılığı yoktur.
pub mod vault;
pub use vault::Vault;
pub mod url_parse;
pub mod allowlist;
pub mod scoring;
pub mod lexical;
pub mod dom_rules;
pub mod reasons;
pub mod extract;
pub mod files;
pub mod payment;
pub mod exfil;
pub mod visual;
pub mod tls_rules;
