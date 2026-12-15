use vigil_core::url_parse::parse_url;

#[test]
fn normalization_equivalence() {
    for raw in ["HTTPS://PTT-Odeme-TR.XYZ.:443/x", "https://ptt-odeme-tr.xyz/x"] {
        let p = parse_url(raw).expect(raw);
        assert_eq!(p.host, "ptt-odeme-tr.xyz", "{raw}");
        assert_eq!(p.registrable_domain, "ptt-odeme-tr.xyz", "{raw}");
        assert_eq!(p.port, None, "{raw}");
    }
}

#[test]
fn rejects_non_http() {
    assert!(parse_url("javascript:alert(1)").is_none());
    assert!(parse_url("chrome://settings").is_none());
    assert!(parse_url("file:///C:/x.html").is_none());
    assert!(parse_url("bu bir url değil").is_none());
}

#[test]
fn local_hosts() {
    assert!(parse_url("http://[::1]:8000/").unwrap().is_local);
    assert!(parse_url("http://localhost:5173").unwrap().is_local);
    assert!(parse_url("http://192.168.1.10/").unwrap().is_local);
    assert!(!parse_url("http://kucukforum.localhost:8000/").unwrap().is_local);
}

#[test]
fn decimal_ip_is_public_ip() {
    let p = parse_url("http://134744072/").unwrap();
    assert!(p.is_ip);
    assert_eq!(p.host, "8.8.8.8");
    assert!(!p.is_local);
}

#[test]
fn subdomains_and_registrable() {
    let p = parse_url("https://hgs.ptt.gov.tr.odeme-panel.cfd/").unwrap();
    assert_eq!(p.subdomain_labels, vec!["hgs", "ptt", "gov", "tr"]);
    assert_eq!(p.registrable_domain, "odeme-panel.cfd");
    assert_eq!(p.suffix, "cfd");
    assert_eq!(p.labels, vec!["hgs", "ptt", "gov", "tr", "odeme-panel"]);

    assert_eq!(parse_url("http://a.b.odeme-panel.localhost:8000/").unwrap().registrable_domain, "odeme-panel.localhost");
    assert_eq!(parse_url("https://ptt-borc.github.io/").unwrap().registrable_domain, "ptt-borc.github.io");
    assert_eq!(parse_url("https://www.ptt.gov.tr/").unwrap().registrable_domain, "ptt.gov.tr");
    assert_eq!(parse_url("https://www.ptt.gov.tr/").unwrap().suffix, "gov.tr");
}

#[test]
fn userinfo_and_unicode() {
    assert!(parse_url("https://user@evil.com/").unwrap().has_userinfo);
    let ascii = idna::domain_to_ascii("рtt-borc.com").unwrap(); // ilk harf Kiril
    let p = parse_url(&format!("https://{ascii}/")).unwrap();
    assert!(p.host.starts_with("xn--"));
    assert_eq!(p.host_unicode, "рtt-borc.com");
}
