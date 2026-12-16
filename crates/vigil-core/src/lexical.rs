//! Katman 1: URL/domain kural motoru (spec §6.3).

use crate::allowlist::{hosting_platform_of, match_allowlist};
use crate::scoring::{allow_verdict, make_verdict, Signal, Verdict};
use crate::url_parse::{parse_url, ParsedUrl};
use crate::vault::{Keyword, KeywordMode, Vault};
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;
use unicode_script::{Script, UnicodeScript};

/// Türkçe ASCII katlama + küçük harf (ı→i, ş→s …). Harf hilesi sayılmaz.
pub fn fold(s: &str, v: &Vault) -> String {
    s.chars()
        .map(|c| *v.turkish_fold.get(&c).unwrap_or(&c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// Aksan ve birleşik işaretleri soyar (NFKD): zíraat → ziraat, ptť → ptt, i̇ → i.
/// Türkçe harfler (ı ş ğ ü ö ç) bundan önce `fold` ile katlandığı için etkilenmez.
pub fn strip_marks(s: &str) -> String {
    s.nfkd().filter(|c| !is_combining_mark(*c)).collect()
}

/// Harf hilesi tablosuyla üretilen aday yazımlar (girdinin kendisi hariç, en fazla `cap`).
/// Tek karakterlik eşlemeler her zaman değiştirilir; çok karakterliler ("rn", "vv") için orijinal de denenir.
pub fn homoglyph_candidates(s: &str, v: &Vault, cap: usize) -> Vec<String> {
    let mut variants: Vec<String> = vec![String::new()];
    let mut rest = s;
    while !rest.is_empty() {
        let hit = v.homoglyphs.iter().find(|(k, _)| rest.starts_with(k.as_str()));
        let (consumed, options): (usize, Vec<String>) = match hit {
            Some((k, reps)) => {
                let mut opts = reps.clone();
                if k.chars().count() > 1 {
                    opts.push(k.clone());
                }
                (k.len(), opts)
            }
            None => {
                let c = rest.chars().next().unwrap();
                (c.len_utf8(), vec![c.to_string()])
            }
        };
        let mut next = Vec::with_capacity(variants.len() * options.len());
        'outer: for prefix in &variants {
            for o in &options {
                next.push(format!("{prefix}{o}"));
                if next.len() > cap {
                    break 'outer;
                }
            }
        }
        variants = next;
        rest = &rest[consumed..];
    }
    let mut out: Vec<String> = Vec::new();
    for c in variants {
        if c != s && !out.contains(&c) {
            out.push(c);
        }
    }
    out.truncate(cap);
    out
}

struct LabelView {
    tokens: Vec<String>,
    joined: String,
}

fn view(label: &str) -> LabelView {
    LabelView {
        tokens: label.split('-').filter(|t| !t.is_empty()).map(str::to_string).collect(),
        joined: label.replace('-', ""),
    }
}

fn raw_match(k: &Keyword, views: &[LabelView], whole: &str, scam: &[String]) -> bool {
    let kw = k.text.as_str();
    match k.mode {
        KeywordMode::ExactToken => views.iter().any(|lv| {
            lv.joined == kw
                || lv.tokens.iter().any(|t| {
                    t == kw
                        || scam.iter().any(|s| {
                            (t.len() == kw.len() + s.len())
                                && ((t.starts_with(kw) && t.ends_with(s.as_str())) || (t.starts_with(s.as_str()) && t.ends_with(kw)))
                        })
                })
        }),
        KeywordMode::Substring => views.iter().any(|lv| lv.joined.contains(kw)) || whole.contains(kw),
    }
}

fn fuzzy_match(k: &Keyword, views: &[LabelView]) -> bool {
    if !k.fuzzy {
        return false;
    }
    let kw = k.text.as_str();
    let close = |cand: &str| {
        let (a, b) = (cand.chars().count(), kw.chars().count());
        cand != kw
            && a >= 4
            && a.abs_diff(b) <= 1
            && (strsim::levenshtein(cand, kw) <= 1 || strsim::jaro_winkler(cand, kw) >= 0.92)
    };
    views.iter().any(|lv| close(&lv.joined) || lv.tokens.iter().any(|t| close(t)))
}

/// Host etiketlerinin (public suffix hariç) punycode çözülmüş ve katlanmış hâlleri.
fn folded_unicode_labels(p: &ParsedUrl, v: &Vault) -> Vec<String> {
    p.host_unicode.split('.').take(p.labels.len()).map(|l| fold(l, v)).collect()
}

fn has_mixed_script(p: &ParsedUrl) -> bool {
    p.host_unicode.split('.').any(|label| {
        let (mut latin, mut cyr, mut greek) = (false, false, false);
        for c in label.chars().filter(|c| c.is_alphabetic()) {
            match c.script() {
                Script::Latin => latin = true,
                Script::Cyrillic => cyr = true,
                Script::Greek => greek = true,
                _ => {}
            }
        }
        [latin, cyr, greek].iter().filter(|x| **x).count() > 1
    })
}

/// Harf hilesiyle üretilen alternatif host etiket kümeleri: önce aksanları soyulmuş hâl, sonra her etikette
/// homoglyph adayları (diğer etiketler korunarak; tüm-host substring eşleşmesi için).
fn lookalike_label_sets(labels: &[String], v: &Vault) -> Vec<Vec<String>> {
    let stripped: Vec<String> = labels.iter().map(|l| strip_marks(l)).collect();
    let mut sets = Vec::new();
    if stripped != labels {
        sets.push(stripped.clone());
    }
    for (i, label) in stripped.iter().enumerate() {
        for c in homoglyph_candidates(label, v, 16) {
            let mut set = stripped.clone();
            set[i] = c;
            sets.push(set);
        }
    }
    sets
}

fn views_of(labels: &[String]) -> (Vec<LabelView>, String) {
    let views: Vec<LabelView> = labels.iter().map(|l| view(l)).collect();
    let whole = views.iter().map(|lv| lv.joined.as_str()).collect();
    (views, whole)
}

/// Tüm markalar içinde en güçlü tek marka sinyali (LOOKALIKE > IMPERSONATION > FUZZY; eşitlikte brands.json sırası).
fn brand_signal(p: &ParsedUrl, labels: &[String], v: &Vault) -> Option<(Signal, String)> {
    let (views, whole) = views_of(labels);
    let alternatives: Vec<(Vec<LabelView>, String)> = lookalike_label_sets(labels, v).iter().map(|set| views_of(set)).collect();

    let mut best: Option<(u8, &'static str, String)> = None;
    for brand in &v.brands {
        if brand.official_domains.contains(&p.registrable_domain) {
            continue;
        }
        let raw = brand.keywords.iter().any(|k| raw_match(k, &views, &whole, &v.scam_keywords));
        let (rank, code) = if raw {
            (2, "BRAND_IMPERSONATION")
        } else if brand
            .keywords
            .iter()
            .any(|k| alternatives.iter().any(|(av, aw)| raw_match(k, av, aw, &v.scam_keywords)))
        {
            (3, "BRAND_LOOKALIKE")
        } else if brand.keywords.iter().any(|k| fuzzy_match(k, &views)) {
            (1, "BRAND_FUZZY")
        } else {
            continue;
        };
        if best.as_ref().is_none_or(|(r, _, _)| rank > *r) {
            best = Some((rank, code, brand.id.clone()));
        }
    }
    best.map(|(_, code, id)| (Signal::new(code, Some(id.clone())), id))
}

/// Resmi devlet uzantısı ".gov.tr" taklidi: "ceza-gov-tr.com", "govtr-bilgi.com" ya da alt alan olarak
/// "….gov.tr.baska-site.com". (Gerçek gov.tr adresleri allowlist'ten önce döner, buraya hiç gelmez.)
fn fake_gov_tr(labels: &[String]) -> bool {
    let in_label = labels.iter().any(|l| {
        let tokens: Vec<&str> = l.split('-').collect();
        tokens.iter().any(|t| *t == "govtr") || tokens.windows(2).any(|w| w[0] == "gov" && w[1] == "tr")
    });
    in_label || labels.windows(2).any(|w| w[0] == "gov" && w[1] == "tr")
}

/// URL sinyalleri ve eşleşen marka id'si. Yerel adresler hiç sinyal üretmez.
pub fn url_signals(p: &ParsedUrl, v: &Vault) -> (Vec<Signal>, Option<String>) {
    let mut out = Vec::new();
    if p.is_local {
        return (out, None);
    }
    if p.has_userinfo {
        out.push(Signal::new("AT_SIGN_IN_URL", None));
    }
    if p.is_ip {
        out.push(Signal::new("IP_HOST", None));
        return (out, None);
    }

    let labels = folded_unicode_labels(p, v);
    let brand = brand_signal(p, &labels, v);
    let matched = brand.as_ref().map(|(_, id)| id.clone());
    if let Some((s, _)) = brand {
        out.push(s);
    }

    if fake_gov_tr(&labels) {
        out.push(Signal::new("FAKE_GOV_TR", None));
    }

    let mixed = has_mixed_script(p);
    if mixed {
        out.push(Signal::new("MIXED_SCRIPT", None));
    } else if p.host.contains("xn--") {
        out.push(Signal::new("IDN_DOMAIN", None));
    }
    if let Some(tld) = p.suffix.rsplit('.').next() {
        if v.risky_tlds.contains(tld) {
            out.push(Signal::new("SUSPICIOUS_TLD", Some(format!(".{tld}"))));
        }
    }
    if p.subdomain_labels.len() >= 4 {
        out.push(Signal::new("EXCESSIVE_SUBDOMAINS", None));
    }
    let joined: Vec<String> = labels.iter().map(|l| strip_marks(l).replace('-', "")).collect();
    if let Some(kw) = v.scam_keywords.iter().find(|kw| joined.iter().any(|j| j.contains(kw.as_str()))) {
        out.push(Signal::new("SCAM_KEYWORD", Some(kw.clone())));
    }
    if hosting_platform_of(&p.host, v).is_some() {
        out.push(Signal::new("HOSTED_ON_SHARED_PLATFORM", None));
    }
    if v.shorteners.contains(&p.registrable_domain) {
        out.push(Signal::new("URL_SHORTENER", None));
    }
    if p.host.len() > 50 {
        out.push(Signal::new("LONG_HOST", None));
    }
    (out, matched)
}

/// Bir URL'i analiz eder; http/https değilse veya bozuksa `None`.
pub fn analyze_url(raw: &str, v: &Vault) -> Option<Verdict> {
    let p = parse_url(raw)?;
    Some(analyze_parsed(&p, v))
}

pub fn analyze_parsed(p: &ParsedUrl, v: &Vault) -> Verdict {
    if !p.is_local {
        if let Some(src) = match_allowlist(p, v) {
            return allow_verdict(p, src);
        }
    }
    let (signals, brand) = url_signals(p, v);
    make_verdict(p, signals, brand)
}
