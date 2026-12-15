//! Gerekçe kodlarını sade Türkçe cümlelere çevirir (eklentideki renderReasons ile aynı kural).

use crate::vault::Vault;

/// En fazla 3 satır; ALLOWLISTED ve metni olmayan kodlar atlanır; tekrar yok.
pub fn render_reasons(reasons: &[String], host: &str, v: &Vault) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in reasons {
        let (code, detail) = r.split_once(':').unwrap_or((r.as_str(), ""));
        if code == "ALLOWLISTED" {
            continue;
        }
        let Some(tpl) = v.reason_texts.get(code) else { continue };
        let brand = v.brand(detail).map(|b| b.name.as_str()).unwrap_or(detail);
        let line = tpl.replace("{host}", host).replace("{brand}", brand).replace("{detail}", detail);
        if !out.contains(&line) {
            out.push(line);
        }
        if out.len() >= 3 {
            break;
        }
    }
    out
}
