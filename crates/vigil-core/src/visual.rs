//! Yerel görsel benzerlik eşleştirme motoru (dual 128-bit dHash + Hamming mesafesi). Ağ ve dosya I/O yok.

use crate::url_parse::ParsedUrl;
use crate::vault::Vault;

pub const DHASH_HEX_LEN: usize = 32;
/// 128 bit içinde <= 15 bit fark (~%88.3+ benzerlik) -> kritik klon uyarısı.
pub const MATCH_MAX_DIST: u32 = 15;
/// 128 bit içinde 16..=23 bit fark (~%82.0-%87.5 benzerlik) -> olası klon uyarısı.
pub const LIKELY_MAX_DIST: u32 = 23;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualEntry {
    pub brand_id: String,
    pub label: String,
    pub hash: [u8; 16],
}

#[derive(Debug, Clone, PartialEq)]
pub struct VisualMatch {
    pub brand_id: String,
    pub distance: u32,
    pub similarity: f64,
    pub is_critical: bool,
}

/// Tam 32 ASCII hex karakteri 16 baytlık (128-bit) imzaya çevirir.
pub fn parse_dhash_hex(hex: &str) -> Option<[u8; 16]> {
    let bytes = hex.as_bytes();
    if bytes.len() != DHASH_HEX_LEN {
        return None;
    }
    let mut out = [0u8; 16];
    for i in 0..16 {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn hamming_distance(a: &[u8; 16], b: &[u8; 16]) -> u32 {
    a.iter().zip(b.iter()).map(|(x, y)| (x ^ y).count_ones()).sum()
}

pub fn similarity(dist: u32) -> f64 {
    1.0 - (dist as f64 / 128.0)
}

/// Verilen 128-bit dHash'i, resmi alanı `p.registrable_domain` olmayan kurum imzalarıyla kıyaslar.
pub fn match_visual(p: &ParsedUrl, hash_hex: &str, v: &Vault) -> Option<VisualMatch> {
    let target = parse_dhash_hex(hash_hex)?;
    let mut best: Option<(u32, &str)> = None;
    for entry in &v.visual_hashes {
        let Some(brand) = v.brand(&entry.brand_id) else { continue };
        if brand.official_domains.contains(&p.registrable_domain) {
            continue;
        }
        let d = hamming_distance(&target, &entry.hash);
        if d <= LIKELY_MAX_DIST && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, entry.brand_id.as_str()));
        }
    }
    let (distance, brand_id) = best?;
    Some(VisualMatch {
        brand_id: brand_id.to_string(),
        distance,
        similarity: similarity(distance),
        is_critical: distance <= MATCH_MAX_DIST,
    })
}
