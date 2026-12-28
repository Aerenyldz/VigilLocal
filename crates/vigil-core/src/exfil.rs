//! Arka plan veri sızdırma (exfiltration) ve şüpheli form hedefi kuralları. Tamamen yerel, ağ yok.

use crate::allowlist::{match_allowlist, AllowSource};
use crate::scoring::{allow_verdict, make_verdict, Signal, Verdict};
use crate::url_parse::{parse_url, ParsedUrl};
use crate::vault::Vault;
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExfilRiskKind {
    Safe,
    CrossDomainPost,
    SensitiveCrossDomain,
    KnownExfilEndpoint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExfilCheck {
    pub page_url: String,
    pub target_url: String,
    pub method: String,
    pub has_sensitive_payload: bool,
    pub page_has_sensitive_form: bool,
}

/// Hedef bilinen bir veri sızdırma uç noktası (Telegram, Discord webhook, Formspree, ham genel IP...) mı?
pub fn is_known_exfil_target(target: &ParsedUrl, raw_target_url: &str, v: &Vault) -> Option<String> {
    if target.is_ip && !target.is_local {
        return Some(target.host.clone());
    }
    if v.known_exfil_hosts
        .iter()
        .any(|h| target.host == *h || target.host.ends_with(&format!(".{h}")))
    {
        return Some(target.host.clone());
    }
    if let Ok(parsed) = Url::parse(raw_target_url.trim()) {
        let host_path = format!("{}{}", target.host, parsed.path().to_ascii_lowercase());
        if v.known_exfil_prefixes.iter().any(|p| host_path.starts_with(p.as_str())) {
            return Some(target.host.clone());
        }
    }
    None
}

/// Hedef güvenilir ödeme altyapısı veya resmi kurum/banka mı?
/// Not: Bilinen sızdırma uç noktaları (`api.telegram.org`, `discord.com/api/webhooks`, `docs.google.com/forms`)
/// çağıran tarafta bu fonksiyondan ÖNCE kontrol edilmelidir.
pub fn is_trusted_payment_or_official(target: &ParsedUrl, v: &Vault) -> bool {
    if target.is_local {
        return true;
    }
    if v.trusted_payment_domains.contains(&target.registrable_domain)
        || v.trusted_payment_domains.contains(&target.host)
    {
        return true;
    }
    matches!(
        match_allowlist(target, v),
        Some(AllowSource::TrOfficial | AllowSource::OfficialSuffix | AllowSource::BrandOfficial)
    )
}

pub fn analyze_exfil(req: &ExfilCheck, v: &Vault) -> Option<Verdict> {
    let page = parse_url(&req.page_url)?;
    let target = parse_url(&req.target_url)?;
    if page.is_local {
        return Some(make_verdict(&page, vec![], None));
    }
    if let Some(src) = match_allowlist(&page, v) {
        return Some(allow_verdict(&page, src));
    }

    let mut signals = Vec::new();
    let method_upper = req.method.trim().to_ascii_uppercase();
    let is_write_method = matches!(method_upper.as_str(), "POST" | "PUT" | "PATCH" | "BEACON" | "FORM");

    if let Some(ep) = is_known_exfil_target(&target, &req.target_url, v) {
        if req.page_has_sensitive_form || req.has_sensitive_payload {
            signals.push(Signal::new("EXFIL_KNOWN_ENDPOINT", Some(ep)));
        }
    } else if target.registrable_domain != page.registrable_domain
        && !is_trusted_payment_or_official(&target, v)
    {
        if req.has_sensitive_payload {
            signals.push(Signal::new(
                "EXFIL_SENSITIVE_CROSS_DOMAIN",
                Some(target.registrable_domain.clone()),
            ));
        } else if req.page_has_sensitive_form
            && is_write_method
            && !v.analytics_ignore_domains.contains(&target.registrable_domain)
        {
            signals.push(Signal::new(
                "EXFIL_CROSS_DOMAIN_POST",
                Some(target.registrable_domain.clone()),
            ));
        }
    }

    Some(make_verdict(&page, signals, None))
}
