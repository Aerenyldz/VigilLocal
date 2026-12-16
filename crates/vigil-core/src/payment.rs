//! Pano korsanı (clipper) tespiti: zararlı yazılımlar kopyalanan IBAN'ı ya da kripto adresini fark ettirmeden
//! kendi numarasıyla değiştirir. Kopyalanan bir ödeme numarası birkaç yüz milisaniye içinde başka bir numarayla
//! değişirse bu bir insanın yapabileceği bir şey değildir: alarm.

use serde::Serialize;

/// Bir değişimin "kullanıcı değil, yazılım" sayılacağı en uzun süre.
pub const SWAP_WINDOW_MS: u64 = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PaymentKind {
    Iban,
    Bitcoin,
    Ethereum,
    Tron,
}

impl PaymentKind {
    pub fn label(&self) -> &'static str {
        match self {
            PaymentKind::Iban => "IBAN",
            PaymentKind::Bitcoin => "Bitcoin adresi",
            PaymentKind::Ethereum => "Ethereum adresi",
            PaymentKind::Tron => "Tron (USDT) adresi",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentId {
    pub kind: PaymentKind,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipperAlert {
    pub kind: PaymentKind,
    pub before: String,
    pub after: String,
}

fn iban_valid(s: &str) -> bool {
    let rearranged = s[4..].chars().chain(s[..4].chars());
    let mut rem: u32 = 0;
    for c in rearranged {
        let v = match c.to_digit(36) {
            Some(v) => v,
            None => return false,
        };
        rem = if v >= 10 { (rem * 100 + v) % 97 } else { (rem * 10 + v) % 97 };
    }
    rem == 1
}

fn find_ibans(text: &str, out: &mut Vec<PaymentId>) {
    let compact: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_uppercase).collect();
    let mut i = 0;
    while i + 4 <= compact.len() {
        let head = &compact[i..i + 4];
        let starts = head[0].is_ascii_uppercase() && head[1].is_ascii_uppercase() && head[2].is_ascii_digit() && head[3].is_ascii_digit();
        let boundary = i == 0 || !compact[i - 1].is_ascii_alphanumeric();
        if starts && boundary {
            let run = compact[i..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
            let found = (15..=run.min(34)).rev().find(|&len| {
                let cand: String = compact[i..i + len].iter().collect();
                iban_valid(&cand)
            });
            if let Some(len) = found {
                out.push(PaymentId { kind: PaymentKind::Iban, value: compact[i..i + len].iter().collect() });
                i += len;
                continue;
            }
        }
        i += 1;
    }
}

fn is_base58(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii_alphanumeric() && !matches!(c, '0' | 'O' | 'I' | 'l'))
}

fn crypto_kind(tok: &str) -> Option<PaymentKind> {
    let n = tok.len();
    if n == 42 && tok.starts_with("0x") && tok[2..].chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(PaymentKind::Ethereum);
    }
    if tok.starts_with("bc1")
        && (14..=74).contains(&n)
        && tok[3..].chars().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
        && !tok[3..].contains(['1', 'b', 'i', 'o'])
    {
        return Some(PaymentKind::Bitcoin);
    }
    if (tok.starts_with('1') || tok.starts_with('3')) && (26..=35).contains(&n) && is_base58(tok) {
        return Some(PaymentKind::Bitcoin);
    }
    if tok.starts_with('T') && n == 34 && is_base58(tok) {
        return Some(PaymentKind::Tron);
    }
    None
}

/// Metindeki IBAN'lar (sağlaması geçerli) ve kripto adresleri.
pub fn find_payment_ids(text: &str) -> Vec<PaymentId> {
    let mut out = Vec::new();
    find_ibans(text, &mut out);
    for tok in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        if let Some(kind) = crypto_kind(tok) {
            out.push(PaymentId { kind, value: tok.to_string() });
        }
    }
    out
}

/// Ekranda gösterirken ortasını gizler: "TR33 •••• 1326".
pub fn mask(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= 8 {
        return value.to_string();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head} •••• {tail}")
}

/// Son kopyalanan ödeme numarasını hatırlar; kısa sürede başka bir numarayla değişirse uyarır.
#[derive(Debug, Default)]
pub struct ClipperGuard {
    last: Option<(PaymentId, u64)>,
}

impl ClipperGuard {
    pub fn observe(&mut self, text: &str, at_ms: u64) -> Option<ClipperAlert> {
        let ids = find_payment_ids(text);
        if ids.len() != 1 {
            self.last = None;
            return None;
        }
        let id = ids.into_iter().next().unwrap();
        let alert = match &self.last {
            Some((prev, t)) if prev.kind == id.kind && prev.value != id.value && at_ms.saturating_sub(*t) <= SWAP_WINDOW_MS => {
                Some(ClipperAlert { kind: id.kind, before: prev.value.clone(), after: id.value.clone() })
            }
            _ => None,
        };
        self.last = Some((id, at_ms));
        alert
    }
}
