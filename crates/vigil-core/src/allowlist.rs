//! Güvenilir domain kısayolu. Barındırma platformları ve kısaltıcılar hiçbir kaynaktan güvenilir sayılmaz.

use crate::url_parse::ParsedUrl;
use crate::vault::Vault;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllowSource {
    TrOfficial,
    OfficialSuffix,
    BrandOfficial,
    Global,
    Tranco,
}

impl AllowSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            AllowSource::TrOfficial => "tr_official",
            AllowSource::OfficialSuffix => "official_suffix",
            AllowSource::BrandOfficial => "brand_official",
            AllowSource::Global => "global",
            AllowSource::Tranco => "tranco",
        }
    }
}

/// Host bir barındırma platformunun kendisi ya da altındaysa platform adını döner.
pub fn hosting_platform_of<'a>(host: &str, v: &'a Vault) -> Option<&'a str> {
    v.hosting_platforms
        .iter()
        .find(|p| host == p.as_str() || host.ends_with(&format!(".{p}")))
        .map(String::as_str)
}

pub fn match_allowlist(p: &ParsedUrl, v: &Vault) -> Option<AllowSource> {
    if p.is_ip || hosting_platform_of(&p.host, v).is_some() || v.shorteners.contains(&p.registrable_domain) {
        return None;
    }
    let reg = &p.registrable_domain;
    if v.tr_domains.contains(reg) {
        return Some(AllowSource::TrOfficial);
    }
    if v.official_suffixes.iter().any(|s| p.suffix == *s || reg.ends_with(&format!(".{s}"))) {
        return Some(AllowSource::OfficialSuffix);
    }
    if v.brands.iter().any(|b| b.official_domains.iter().any(|d| d == reg)) {
        return Some(AllowSource::BrandOfficial);
    }
    if v.global_domains.contains(reg) {
        return Some(AllowSource::Global);
    }
    if v.tranco.contains(reg) {
        return Some(AllowSource::Tranco);
    }
    None
}

/// Form kalkanı ve sayfa analizi açısından güvenilir mi: allowlist veya bu bilgisayar/yerel ağ
/// (localhost, 127.0.0.0/8, 192.168.x.x …). `*.localhost` adları yerel sayılmaz.
pub fn is_trusted(p: &ParsedUrl, v: &Vault) -> bool {
    p.is_local || match_allowlist(p, v).is_some()
}
