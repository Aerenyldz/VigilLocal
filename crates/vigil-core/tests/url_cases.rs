use vigil_core::lexical::analyze_url;
use vigil_core::Vault;

#[test]
fn shared_url_cases() {
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/url_cases.json")).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let cases = doc["cases"].as_array().unwrap();
    assert!(cases.len() >= 40);
    let with_tranco = Vault::embedded().clone().with_tranco(vec!["ornek-populer-site.com".to_string()]);
    let mut failures = vec![];
    for c in cases {
        let url = c["url"].as_str().unwrap();
        let vault = if c["needs_tranco"].as_bool().unwrap() { &with_tranco } else { Vault::embedded() };
        let r = analyze_url(url, vault).unwrap_or_else(|| panic!("analiz edilemedi: {url}"));
        let expect = c["expect"].as_str().unwrap();
        let got = serde_json::to_value(r.verdict).unwrap();
        if got != expect {
            failures.push(format!("{url}: beklenen {expect}, gelen {got} ({}) {:?}", r.score, r.reasons));
            continue;
        }
        for p in c["must_include"].as_array().unwrap() {
            let p = p.as_str().unwrap();
            if !r.reasons.iter().any(|x| x.starts_with(p)) {
                failures.push(format!("{url}: '{p}' yok, gelen {:?}", r.reasons));
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
