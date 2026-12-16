//! Serbest metinden (SMS, WhatsApp mesajı, e-posta, pano) link çıkarma. Ağ yok, metin saklanmaz.

/// En fazla bu kadar link döner.
pub const MAX_LINKS: usize = 10;
/// Çok büyük metinlerde yalnızca ilk bu kadar karakter taranır.
pub const MAX_SCAN_CHARS: usize = 20_000;

fn is_wrapper(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '`' | '«' | '»' | '“' | '”')
}

fn is_trailing_punct(c: char) -> bool {
    matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '…')
}

/// "alan.uzanti" biçiminde mi? En az iki etiket; son etiket (uzantı) yalnızca harf ve ≥2 karakter
/// (1.2.3 sürümleri, 10.50 tutarları elenir).
fn looks_like_domain(tok: &str) -> bool {
    let host = tok.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    let label_ok = |l: &str| {
        !l.is_empty() && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    let tld = labels[labels.len() - 1];
    labels.iter().all(|l| label_ok(l)) && tld.chars().count() >= 2 && tld.chars().all(char::is_alphabetic)
}

/// Metindeki linkler: şemalı (http/https), `www.` ile başlayan ve şemasız alan adları (SMS dolandırıcılığında
/// yaygın: `hgs-borc.xyz/odeme`). E-posta adresleri, sürüm numaraları ve tutarlar alınmaz. Tekrarsız, en fazla 10.
pub fn extract_links(text: &str) -> Vec<String> {
    let text = text.char_indices().nth(MAX_SCAN_CHARS).map(|(i, _)| &text[..i]).unwrap_or(text);
    let mut out: Vec<String> = Vec::new();
    for raw in text.split(is_wrapper) {
        let tok = raw.trim_start_matches(is_trailing_punct).trim_end_matches(is_trailing_punct);
        if tok.is_empty() {
            continue;
        }
        let lower = tok.to_lowercase();
        let url = if lower.starts_with("http://") || lower.starts_with("https://") {
            tok.to_string()
        } else if tok.contains('@') || tok.contains("://") {
            continue;
        } else if looks_like_domain(tok) {
            format!("http://{tok}")
        } else {
            continue;
        };
        if !out.contains(&url) {
            out.push(url);
            if out.len() >= MAX_LINKS {
                break;
            }
        }
    }
    out
}
