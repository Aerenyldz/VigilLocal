//! VigilLocal çekirdeğinin WebAssembly yüzü. Eklenti, yerel motor kapalıyken aynı kuralları bununla uygular.

use serde::Serialize;
use std::cell::RefCell;
use vigil_core::allowlist::is_trusted;
use vigil_core::dom_rules::{analyze_dom, DomSignals};
use vigil_core::exfil::{analyze_exfil, ExfilCheck};
use vigil_core::lexical::analyze_url;
use vigil_core::url_parse::parse_url;
use vigil_core::Vault;
use wasm_bindgen::prelude::*;

thread_local! {
    static VAULT: RefCell<Vault> = RefCell::new(Vault::embedded().clone());
}

/// Eklentiye gömülü Tranco alt kümesini (ilk 10K) ekler.
#[wasm_bindgen]
pub fn init_tranco(domains: Vec<String>) {
    VAULT.with(|v| {
        let current = v.borrow().clone();
        *v.borrow_mut() = current.with_tranco(domains);
    });
}

/// URL kararı (`Verdict` nesnesi) ya da http/https değilse `null`.
#[wasm_bindgen]
pub fn check_url(url: &str) -> JsValue {
    VAULT.with(|v| match analyze_url(url, &v.borrow()) {
        Some(verdict) => verdict
            .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
            .unwrap_or(JsValue::NULL),
        None => JsValue::NULL,
    })
}

/// Sayfa (DOM) sinyalleriyle karar: motor kapalıyken eklenti sahte kurum sayfalarını yine yakalar.
/// Sinyaller geçersizse veya adres http/https değilse `null`.
#[wasm_bindgen]
pub fn check_dom(url: &str, signals: JsValue) -> JsValue {
    let Ok(s) = serde_wasm_bindgen::from_value::<DomSignals>(signals) else { return JsValue::NULL };
    if s.validate().is_err() {
        return JsValue::NULL;
    }
    VAULT.with(|v| match analyze_dom(url, &s, &v.borrow()) {
        Some(verdict) => verdict
            .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
            .unwrap_or(JsValue::NULL),
        None => JsValue::NULL,
    })
}

/// Veri sızdırma (exfiltration) hedefi analizi: motor kapalıyken aynı kurallar WASM'da çalışır.
#[wasm_bindgen]
pub fn check_exfil(req: JsValue) -> JsValue {
    let Ok(input) = serde_wasm_bindgen::from_value::<ExfilCheck>(req) else { return JsValue::NULL };
    VAULT.with(|v| match analyze_exfil(&input, &v.borrow()) {
        Some(verdict) => verdict
            .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
            .unwrap_or(JsValue::NULL),
        None => JsValue::NULL,
    })
}

/// Adres güvenilir mi: resmi kurum, banka, ödeme altyapısı, popüler site ya da bu bilgisayar/yerel ağ?
#[wasm_bindgen]
pub fn is_trusted_host(url: &str) -> bool {
    VAULT.with(|v| parse_url(url).map(|p| is_trusted(&p, &v.borrow())).unwrap_or(false))
}

#[wasm_bindgen]
pub fn rules_version() -> String {
    VAULT.with(|v| v.borrow().version.clone())
}
