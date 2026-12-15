use vigil_core::allowlist::{match_allowlist, AllowSource};
use vigil_core::url_parse::parse_url;
use vigil_core::Vault;

fn m(url: &str) -> Option<AllowSource> {
    match_allowlist(&parse_url(url).unwrap(), Vault::embedded())
}

#[test]
fn official_and_known_domains_allowed() {
    assert!(m("https://hgsmusteri.ptt.gov.tr/").is_some());
    assert_eq!(m("https://www.turkiye.gov.tr/"), Some(AllowSource::OfficialSuffix));
    assert_eq!(m("https://www.garantibbva.com.tr/"), Some(AllowSource::TrOfficial));
    assert_eq!(m("https://accounts.google.com/"), Some(AllowSource::BrandOfficial));
    assert_eq!(m("https://github.com/x"), Some(AllowSource::Global));
}

#[test]
fn platforms_shorteners_and_unknown_not_allowed() {
    assert_eq!(m("https://docs.google.com/forms/x"), None);
    assert_eq!(m("https://bit.ly/x"), None);
    assert_eq!(m("https://ptt-odeme-tr.xyz/"), None);
    assert_eq!(m("https://foo.github.io/"), None);
}

#[test]
fn tranco_allows_but_not_platforms() {
    let v = Vault::embedded().clone().with_tranco(vec!["ornek-site.com".into(), "github.io".into()]);
    assert_eq!(match_allowlist(&parse_url("https://www.ornek-site.com/").unwrap(), &v), Some(AllowSource::Tranco));
    assert_eq!(match_allowlist(&parse_url("https://ptt.github.io/").unwrap(), &v), None);
}

#[test]
fn trusted_includes_local_hosts_but_not_dot_localhost_names() {
    use vigil_core::allowlist::is_trusted;
    let v = Vault::embedded();
    assert!(is_trusted(&parse_url("http://localhost:5173/").unwrap(), v));
    assert!(is_trusted(&parse_url("http://192.168.1.1/").unwrap(), v));
    assert!(is_trusted(&parse_url("https://www.ptt.gov.tr/").unwrap(), v));
    assert!(!is_trusted(&parse_url("http://kucukdukkan.localhost:8000/").unwrap(), v));
    assert!(!is_trusted(&parse_url("https://forms.office.com/r/x").unwrap(), v));
}
