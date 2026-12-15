//! URL ayrıştırma: WHATWG kuralları (tarayıcıyla aynı) + Public Suffix List (özel bölüm dahil, gömülü).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::{Host, Url};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUrl {
    pub scheme: String,
    /// Küçük harf, ASCII (punycode), sondaki nokta yok; IPv6 köşeli parantezsiz.
    pub host: String,
    /// Punycode çözülmüş hâli (Kiril/Türkçe harfler burada görünür).
    pub host_unicode: String,
    /// Varsayılan port ise `None`.
    pub port: Option<u16>,
    pub has_userinfo: bool,
    pub is_ip: bool,
    /// Loopback, özel ağ, link-local IP veya tam `localhost`.
    pub is_local: bool,
    pub registrable_domain: String,
    pub suffix: String,
    /// Public suffix hariç tüm host etiketleri.
    pub labels: Vec<String>,
    /// Kayıtlı domainden önceki etiketler.
    pub subdomain_labels: Vec<String>,
}

fn ipv4_is_local(ip: &Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified()
}

fn ipv6_is_local(ip: &Ipv6Addr) -> bool {
    let seg0 = ip.segments()[0];
    ip.is_loopback() || ip.is_unspecified() || (seg0 & 0xfe00) == 0xfc00 || (seg0 & 0xffc0) == 0xfe80
}

/// Yalnızca http/https adresleri ayrıştırılır; diğerleri ve bozuk girdiler `None`.
pub fn parse_url(raw: &str) -> Option<ParsedUrl> {
    let url = Url::parse(raw.trim()).ok()?;
    let scheme = url.scheme().to_string();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let has_userinfo = !url.username().is_empty() || url.password().is_some();
    let port = url.port();

    let (host, is_ip, is_local) = match url.host()? {
        Host::Ipv4(ip) => (ip.to_string(), true, ipv4_is_local(&ip)),
        Host::Ipv6(ip) => (ip.to_string(), true, ipv6_is_local(&ip)),
        Host::Domain(d) => {
            let h = d.trim_end_matches('.').to_ascii_lowercase();
            if h.is_empty() {
                return None;
            }
            // Bazı biçimler Domain olarak gelebilir; IP'ye benziyorsa yine IP sayılır.
            if let Ok(ip) = h.parse::<IpAddr>() {
                let local = match ip {
                    IpAddr::V4(v4) => ipv4_is_local(&v4),
                    IpAddr::V6(v6) => ipv6_is_local(&v6),
                };
                (h, true, local)
            } else {
                let local = h == "localhost";
                (h, false, local)
            }
        }
    };

    if is_ip {
        return Some(ParsedUrl {
            scheme,
            host_unicode: host.clone(),
            registrable_domain: host.clone(),
            suffix: String::new(),
            labels: vec![host.clone()],
            subdomain_labels: vec![],
            host,
            port,
            has_userinfo,
            is_ip,
            is_local,
        });
    }

    let suffix = psl::suffix_str(&host)
        .map(str::to_string)
        .unwrap_or_else(|| host.rsplit('.').next().unwrap_or(&host).to_string());
    let registrable_domain = psl::domain_str(&host).map(str::to_string).unwrap_or_else(|| host.clone());

    let without_suffix = host
        .strip_suffix(&suffix)
        .map(|s| s.trim_end_matches('.'))
        .unwrap_or(&host);
    let labels: Vec<String> = if without_suffix.is_empty() {
        vec![]
    } else {
        without_suffix.split('.').map(str::to_string).collect()
    };
    let subdomain_labels = if registrable_domain != host && !labels.is_empty() {
        labels[..labels.len() - 1].to_vec()
    } else {
        vec![]
    };
    let (host_unicode, _) = idna::domain_to_unicode(&host);

    Some(ParsedUrl {
        scheme,
        host,
        host_unicode,
        port,
        has_userinfo,
        is_ip,
        is_local,
        registrable_domain,
        suffix,
        labels,
        subdomain_labels,
    })
}
