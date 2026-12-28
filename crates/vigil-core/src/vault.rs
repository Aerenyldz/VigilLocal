//! Marka/domain veri kasası (brand-vault). Veriler derleme anında gömülür; çalışma anında dosya veya ağ yok.

use crate::visual::{parse_dhash_hex, VisualEntry};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeywordMode {
    ExactToken,
    Substring,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Keyword {
    pub text: String,
    pub mode: KeywordMode,
    pub fuzzy: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Brand {
    pub id: String,
    pub name: String,
    pub official_domains: Vec<String>,
    pub keywords: Vec<Keyword>,
}

#[derive(Debug, Clone)]
pub struct Vault {
    pub version: String,
    pub official_suffixes: HashSet<String>,
    pub tr_domains: HashSet<String>,
    pub global_domains: HashSet<String>,
    pub tranco: HashSet<String>,
    pub brands: Vec<Brand>,
    pub turkish_fold: HashMap<char, char>,
    /// Homoglyph tablosu; anahtar uzunluğuna göre azalan sırada (çok karakterliler önce).
    pub homoglyphs: Vec<(String, Vec<String>)>,
    pub risky_tlds: HashSet<String>,
    pub shorteners: HashSet<String>,
    pub hosting_platforms: Vec<String>,
    pub scam_keywords: Vec<String>,
    pub reason_texts: HashMap<String, String>,
    pub known_exfil_hosts: HashSet<String>,
    pub known_exfil_prefixes: Vec<String>,
    pub trusted_payment_domains: HashSet<String>,
    pub analytics_ignore_domains: HashSet<String>,
    pub visual_hashes: Vec<VisualEntry>,
}

/// Gömülü dosyalar, sürüm hash'i için alfabetik sırada.
const SOURCES: [(&str, &str); 11] = [
    ("brands.json", include_str!("../../../brand-vault/brands.json")),
    ("exfil_endpoints.json", include_str!("../../../brand-vault/exfil_endpoints.json")),
    ("global_allowlist.json", include_str!("../../../brand-vault/global_allowlist.json")),
    ("homoglyphs.json", include_str!("../../../brand-vault/homoglyphs.json")),
    ("hosting_platforms.json", include_str!("../../../brand-vault/hosting_platforms.json")),
    ("reason_texts_tr.json", include_str!("../../../brand-vault/reason_texts_tr.json")),
    ("risky_tlds.json", include_str!("../../../brand-vault/risky_tlds.json")),
    ("scam_keywords.json", include_str!("../../../brand-vault/scam_keywords.json")),
    ("shorteners.json", include_str!("../../../brand-vault/shorteners.json")),
    ("tr_allowlist.json", include_str!("../../../brand-vault/tr_allowlist.json")),
    ("visual_hashes.json", include_str!("../../../brand-vault/visual_hashes.json")),
];

#[derive(Deserialize)]
struct TrAllowlistFile {
    official_suffixes: Vec<String>,
    domains: Vec<TrDomain>,
}
#[derive(Deserialize)]
struct TrDomain {
    domain: String,
}
#[derive(Deserialize)]
struct DomainsFile {
    domains: Vec<String>,
}
#[derive(Deserialize)]
struct BrandsFile {
    brands: Vec<Brand>,
}
#[derive(Deserialize)]
struct HomoglyphsFile {
    turkish_fold: HashMap<String, String>,
    map: HashMap<String, Vec<String>>,
}
#[derive(Deserialize)]
struct TldsFile {
    tlds: Vec<String>,
}
#[derive(Deserialize)]
struct KeywordsFile {
    keywords: Vec<String>,
}
#[derive(Deserialize)]
struct TextsFile {
    texts: HashMap<String, String>,
}
#[derive(Deserialize)]
struct ExfilFile {
    known_exfil_hosts: Vec<String>,
    known_exfil_prefixes: Vec<String>,
    trusted_payment_domains: Vec<String>,
    analytics_ignore_domains: Vec<String>,
}
#[derive(Deserialize)]
struct VisualHashesFile {
    entries: Vec<VisualHashItem>,
}
#[derive(Deserialize)]
struct VisualHashItem {
    brand_id: String,
    label: String,
    hash: String,
}

fn source(name: &str) -> &'static str {
    SOURCES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, s)| *s)
        .expect("gömülü vault dosyası")
}

fn parse<T: for<'de> Deserialize<'de>>(name: &str) -> T {
    serde_json::from_str(source(name)).unwrap_or_else(|e| panic!("brand-vault/{name} bozuk: {e}"))
}

fn first_char(s: &str) -> char {
    s.chars().next().expect("boş olmayan karakter")
}

impl Vault {
    /// Derleme anında gömülü kasa. Tranco boş gelir; daemon `with_tranco` ile ekler.
    pub fn embedded() -> &'static Vault {
        static V: OnceLock<Vault> = OnceLock::new();
        V.get_or_init(Vault::build_embedded)
    }

    fn build_embedded() -> Vault {
        let mut h = Sha256::new();
        for (_, content) in SOURCES.iter() {
            h.update(content.as_bytes());
        }
        let digest = h.finalize();
        let version: String = digest.iter().map(|b| format!("{b:02x}")).collect::<String>()[..12].to_string();

        let tr: TrAllowlistFile = parse("tr_allowlist.json");
        let global: DomainsFile = parse("global_allowlist.json");
        let brands: BrandsFile = parse("brands.json");
        let hg: HomoglyphsFile = parse("homoglyphs.json");
        let tlds: TldsFile = parse("risky_tlds.json");
        let shorteners: DomainsFile = parse("shorteners.json");
        let hosting: DomainsFile = parse("hosting_platforms.json");
        let scam: KeywordsFile = parse("scam_keywords.json");
        let texts: TextsFile = parse("reason_texts_tr.json");
        let exfil: ExfilFile = parse("exfil_endpoints.json");
        let visual_file: VisualHashesFile = parse("visual_hashes.json");
        let visual_hashes: Vec<VisualEntry> = visual_file
            .entries
            .into_iter()
            .map(|e| {
                let hash = parse_dhash_hex(&e.hash)
                    .unwrap_or_else(|| panic!("brand-vault/visual_hashes.json geçersiz dHash: {}", e.hash));
                VisualEntry { brand_id: e.brand_id, label: e.label, hash }
            })
            .collect();

        let mut homoglyphs: Vec<(String, Vec<String>)> = hg.map.into_iter().collect();
        homoglyphs.sort_by(|a, b| b.0.chars().count().cmp(&a.0.chars().count()).then(a.0.cmp(&b.0)));

        Vault {
            version,
            official_suffixes: tr.official_suffixes.into_iter().collect(),
            tr_domains: tr.domains.into_iter().map(|d| d.domain).collect(),
            global_domains: global.domains.into_iter().collect(),
            tranco: HashSet::new(),
            brands: brands.brands,
            turkish_fold: hg
                .turkish_fold
                .iter()
                .map(|(k, v)| (first_char(k), first_char(v)))
                .collect(),
            homoglyphs,
            risky_tlds: tlds.tlds.into_iter().collect(),
            shorteners: shorteners.domains.into_iter().collect(),
            hosting_platforms: hosting.domains,
            scam_keywords: scam.keywords,
            reason_texts: texts.texts,
            known_exfil_hosts: exfil.known_exfil_hosts.into_iter().map(|s| s.to_ascii_lowercase()).collect(),
            known_exfil_prefixes: exfil.known_exfil_prefixes.into_iter().map(|s| s.to_ascii_lowercase()).collect(),
            trusted_payment_domains: exfil.trusted_payment_domains.into_iter().map(|s| s.to_ascii_lowercase()).collect(),
            analytics_ignore_domains: exfil.analytics_ignore_domains.into_iter().map(|s| s.to_ascii_lowercase()).collect(),
            visual_hashes,
        }
    }

    /// Tranco popüler domain listesini ekler (yalnızca allowlist kısayolu olarak kullanılır).
    pub fn with_tranco(mut self, domains: impl IntoIterator<Item = String>) -> Vault {
        self.tranco.extend(domains.into_iter().map(|d| d.trim().to_ascii_lowercase()).filter(|d| !d.is_empty()));
        self
    }

    /// Testler ve özel kurumsal kurulumlar için görsel dHash imzalarını değiştirir.
    pub fn with_visual_hashes(mut self, entries: Vec<VisualEntry>) -> Vault {
        self.visual_hashes = entries;
        self
    }

    pub fn brand(&self, id: &str) -> Option<&Brand> {
        self.brands.iter().find(|b| b.id == id)
    }
}
