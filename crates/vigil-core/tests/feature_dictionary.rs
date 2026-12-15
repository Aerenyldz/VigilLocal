use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashSet;

fn dictionary() -> Value {
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/FEATURE_DICTIONARY.v1.json"))
        .expect("docs/FEATURE_DICTIONARY.v1.json okunabilmeli");
    serde_json::from_str(&raw).expect("geçerli JSON")
}

#[test]
fn feature_dictionary_contract() {
    let d = dictionary();
    assert_eq!(d["version"], "1");
    let f = d["features"].as_array().expect("features dizisi");
    assert!((35..=45).contains(&f.len()), "öznitelik sayısı: {}", f.len());
    let mut names = HashSet::new();
    for (i, x) in f.iter().enumerate() {
        assert_eq!(x["index"].as_u64(), Some(i as u64), "index sürekliliği bozuk: {i}");
        assert!(names.insert(x["name"].as_str().unwrap().to_string()), "yinelenen ad: {}", x["name"]);
        assert!(["bool", "int", "float", "category"].contains(&x["type"].as_str().unwrap()));
        assert!(["url", "dom", "tls", "visual"].contains(&x["source"].as_str().unwrap()));
        assert!([1, 3, 4].contains(&x["phase"].as_u64().unwrap()));
        assert!(x["range"].is_string() && x["description"].is_string());
    }
    // Kanonik JSON: anahtarlar alfabetik (serde_json::Value BTreeMap), boşluksuz.
    let canon = serde_json::to_string(&d["features"]).unwrap();
    let hash: String = Sha256::digest(canon.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(d["sha256"].as_str().unwrap(), hash, "sha256 güncel değil");
}
