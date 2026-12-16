#![cfg(target_arch = "wasm32")]
use wasm_bindgen_test::*;

#[wasm_bindgen_test]
fn blocks_known_bad_url_like_native_core() {
    let v = vigil_wasm::check_url("https://ptt-odeme-tr.xyz/");
    let verdict = js_sys_get(&v, "verdict");
    assert_eq!(verdict, "BLOCK");
}

#[wasm_bindgen_test]
fn trusted_host_and_non_http() {
    assert!(vigil_wasm::is_trusted_host("https://www.ptt.gov.tr/"));
    assert!(!vigil_wasm::is_trusted_host("https://ptt-odeme-tr.xyz/"));
    assert!(vigil_wasm::check_url("chrome://settings").is_null());
}

#[wasm_bindgen_test]
fn tranco_extends_trust() {
    assert!(!vigil_wasm::is_trusted_host("https://www.ornek-populer-site.com/"));
    vigil_wasm::init_tranco(vec!["ornek-populer-site.com".to_string()]);
    assert!(vigil_wasm::is_trusted_host("https://www.ornek-populer-site.com/"));
}

fn js_sys_get(obj: &wasm_bindgen::JsValue, key: &str) -> String {
    let v: serde_json::Value = serde_wasm_bindgen::from_value(obj.clone()).unwrap();
    v[key].as_str().unwrap().to_string()
}

#[wasm_bindgen_test]
fn local_dev_and_router_pages_are_trusted() {
    assert!(vigil_wasm::is_trusted_host("http://localhost:5173/checkout"));
    assert!(vigil_wasm::is_trusted_host("http://192.168.1.1/"));
    assert!(!vigil_wasm::is_trusted_host("http://kucukdukkan.localhost:8000/"));
}

#[wasm_bindgen_test]
fn offline_dom_check_blocks_fake_ispark_page() {
    let signals = serde_json::json!({
        "has_card_field": false, "has_cvv_field": false, "has_expiry_field": false, "has_tckn_field": false,
        "has_sms_code_field": false, "has_password_field": false, "form_action_external": false, "is_https": true,
        "brand_hits": ["ispark"], "has_text_input": true, "scam_phrases": ["ceza"]
    });
    use serde::Serialize;
    let js = signals.serialize(&serde_wasm_bindgen::Serializer::json_compatible()).unwrap();
    let v = vigil_wasm::check_dom("https://zuck.cc/tr/", js);
    assert_eq!(js_sys_get(&v, "verdict"), "BLOCK");
}
