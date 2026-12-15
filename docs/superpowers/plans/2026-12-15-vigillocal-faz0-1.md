# VigilLocal Faz 0 + Faz 1 Implementation Plan (Rev 2: Rust çekirdek)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ağsız Rust çekirdeği (`vigil-core`), onu kullanan yerel servis (`vigil-daemon`) ve aynı çekirdeği WebAssembly olarak çalıştıran Chrome/Edge MV3 eklentisi (gezinme kontrolü, engel sayfası, sarı şerit, canlı form kalkanı) ile ilk çalışan VigilLocal MVP'si.

**Architecture:**
- Tüm URL/DOM kural mantığı `crates/vigil-core` içinde tek kopya. Veriler `brand-vault/` JSON'larında, derleme anında gömülü.
- `vigil-daemon` (axum) yalnızca 127.0.0.1'de ve yalnızca eklenti origin'ine hizmet eder.
- `vigil-wasm` aynı çekirdeği eklentinin çevrimdışı moduna taşır.
- DOM'a özgü form kalkanı eklentide TypeScript.

**Tech Stack:**
- Rust 1.98: `url`, `psl`, `idna`, `strsim`, `unicode-script`, `serde`/`serde_json`, `sha2`; daemon: `axum`, `tokio`, `tower-http`, `tracing`, `lru`; wasm: `wasm-bindgen`, `serde-wasm-bindgen`.
- wasm-pack 0.15.
- TypeScript, Vite, Vitest, jsdom, @types/chrome.
- Python 3.11 yalnızca `tools/`.

**Spec:** `docs/superpowers/specs/2026-12-15-vigillocal-faz0-1-design.md` (Rev 2; "spec §X"). Yol haritası: `docs/ROADMAP.md`.

## Global Constraints

- Komutlar repo kökünden. Rust stable 1.98, `wasm32-unknown-unknown`, wasm-pack 0.15, Node 24, Python `py -3.11`.
- `vigil-core` ağ, dosya sistemi veya saat bağımlılığı taşımaz (saf fonksiyonlar). Vault `include_str!` ile gömülüdür. Tranco dosyası yalnızca daemon'da diskten okunur.
- Daemon dinleme adresi koda sabittir: `127.0.0.1:8765`. Port `VIGIL_PORT` ile değişebilir, adres değişemez.
- Çalışma anında sıfır dış ağ bağlantısı. Tranco indirmesi yalnızca `tools/fetch_tranco.py` ile ve **kullanıcı onayıyla** yapılır.
- Form değerleri hiçbir yerde saklanmaz, loglanmaz, gönderilmez. İstek tipleri `#[serde(deny_unknown_fields)]`.
- Skor `1 − Π(1 − w)`, iki ondalığa yuvarlanır. `< 0.31` ALLOW, `0.31–0.65` WARN, `≥ 0.66` BLOCK. Her kod en fazla bir kez; marka ailesinden yalnızca en güçlü tek sinyal (spec §6.3).
- `reasons` biçimi `"KOD"` veya `"KOD:detay"`. Sıra: ağırlığa göre azalan, eşitse koda göre alfabetik.
- Varsayılan log URL içermez (`VIGIL_DEBUG_LOG_URLS=1` hariç).
- Arayüz metinleri sade Türkçe. Gerekçe metinleri yalnızca `brand-vault/reason_texts_tr.json`'dan gelir.
- Allowlist'e yalnızca resmi olduğundan emin olunan domain girer: eksik domain fazladan uyarı demektir, yanlış domain koruma deliği.
- Ağırlık veya eşik değişikliği spec değişikliğidir. Bir test tutmazsa önce örneğin spec'e uygunluğu kontrol edilir.
- Her commit mesajı `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` satırıyla biter.

## Review Focus

1. **Garip yazılmış URL'ler** (`HTTPS://PTT-Odeme-TR.XYZ.:443/x`, sondaki nokta, büyük harf, port, `http://134744072/`): normalize hâliyle aynı karar verilmeli. Test: Task 3 `normalization_equivalence`.
2. **Bozuk veya aşırı uzun istekler** (geçersiz URL, 5000 karakter URL, 20 KB gövde, fazladan `value` alanı): 422/413 dönmeli, daemon çökmemeli. Test: Task 6 `rejects_oversize_and_extra_fields`.
3. **Yavaş veya kapalı daemon:** eklenti 300 ms sonra WASM çekirdeğe düşmeli, daemon kapalı işaretliyse ağa hiç çıkmamalı. Test: Task 9 `daemon_client` testleri.
4. **Sonradan eklenen kart alanı** (SPA'lar, adım adım ödeme): odakta kalkan çıkmalı, tarama sınırlı kalmalı. Test: Task 8 `observes late-added card field`.
5. **Geçiş izni sonrası yönlendirme:** aynı domainde engel döngüsü olmamalı, başka domaine geçince kontrol sürmeli. `chrome://`, `file://` ve eklenti sayfaları kontrol edilmemeli. Test: Task 9 `pass scope`.

---

### Task 1: Rust workspace + brand-vault verisi + Vault

**Files:**
- Create: `Cargo.toml` (workspace), `.gitignore`, `README.md`
- Create: `brand-vault/*.json` (spec §5'teki 9 dosya)
- Create: `crates/vigil-core/Cargo.toml`, `src/lib.rs`, `src/vault.rs`
- Test: `crates/vigil-core/tests/vault.rs`

**Interfaces:**
- Produces (`vigil_core::vault`):
  - `enum KeywordMode { ExactToken, Substring }` (serde `snake_case`)
  - `struct Keyword { text: String, mode: KeywordMode, fuzzy: bool }`
  - `struct Brand { id: String, name: String, official_domains: Vec<String>, keywords: Vec<Keyword> }`
  - `struct Vault { version: String, official_suffixes: HashSet<String>, tr_domains: HashSet<String>, global_domains: HashSet<String>, tranco: HashSet<String>, brands: Vec<Brand>, turkish_fold: HashMap<char, char>, homoglyphs: Vec<(String, Vec<String>)> /* uzun anahtar önce */, risky_tlds: HashSet<String>, shorteners: HashSet<String>, hosting_platforms: Vec<String>, scam_keywords: Vec<String>, reason_texts: HashMap<String, String> }`
  - `Vault::embedded() -> &'static Vault` (`OnceLock`, `include_str!("../../../brand-vault/…")`)
  - `Vault::with_tranco(self, domains: impl IntoIterator<Item = String>) -> Vault`
  - `version` = 9 JSON dosyasının (alfabetik sırayla) birleşik sha256'sının ilk 12 hex hanesi.
- Veri biçimleri: Rev 1 ile aynı.
  - `tr_allowlist.json`: `{"version","official_suffixes":[...],"domains":[{"domain","category"}]}`
  - `brands.json`: `{"version","brands":[{"id","name","official_domains","keywords":[{"text","mode","fuzzy"}]}]}`
  - `homoglyphs.json`: `{"version","turkish_fold":{"ı":"i","ş":"s","ğ":"g","ü":"u","ö":"o","ç":"c","İ":"i"},"map":{"0":["o"],"1":["l","i"],"3":["e"],"5":["s"],"@":["a"],"rn":["m"],"vv":["w"],"а":["a"],"е":["e"],"о":["o"],"р":["p"],"с":["c"],"х":["x"],"у":["y"],"і":["i"]}}`
  - `risky_tlds.json` `{"version","tlds":[...]}` (noktasız). `shorteners.json` / `hosting_platforms.json` `{"version","domains":[...]}`. `scam_keywords.json` `{"version","keywords":[...]}`. `reason_texts_tr.json` `{"version","texts":{"KOD":"şablon"}}`, şablon değişkenleri `{host}`, `{brand}`, `{detail}`.

**Veri içeriği kuralları:**
- `tr_allowlist.domains` ≥100 kayıt:
  - 20+ banka (ziraatbank.com.tr, isbank.com.tr, garantibbva.com.tr, akbank.com, yapikredi.com.tr, vakifbank.com.tr, halkbank.com.tr, qnb.com.tr, denizbank.com, teb.com.tr, ing.com.tr, enpara.com, kuveytturk.com.tr…)
  - kargo (yurticikargo.com, araskargo.com.tr, mngkargo.com.tr, suratkargo.com.tr, hepsijet.com…)
  - ödeme (iyzico.com, paytr.com, bkm.com.tr, param.com.tr, papara.com…)
  - e-ticaret (trendyol.com, hepsiburada.com, n11.com, sahibinden.com, amazon.com.tr, ciceksepeti.com, yemeksepeti.com, getir.com…)
  - telekom (turkcell.com.tr, vodafone.com.tr, turktelekom.com.tr)
  - `gov.tr` alt domainleri listeye yazılmaz, suffix kuralı kapsar.
- `brands.json` ≥50 marka. Kısa/genel anahtarlar `exact_token`, ≥5 harfli ayırt edici anahtarlar `substring`, ≥5 harflilerde `fuzzy: true`. `turkiye`, `ing`, `banka` anahtar olamaz.
  - Zorunlu id'ler: `ptt` (`ptt` exact), `hgs` (`hgs` exact), `edevlet` (`edevlet` substring, fuzzy), `ziraat` (`ziraat` exact + `ziraatbank` substring), `garanti` (`garanti` exact + `garantibbva` substring), `google` (`google` substring, fuzzy).
- `hosting_platforms`: github.io, web.app, firebaseapp.com, pages.dev, workers.dev, netlify.app, vercel.app, glitch.me, blogspot.com, wixsite.com, weebly.com, sites.google.com, docs.google.com, forms.gle, ngrok.io, ngrok-free.app, herokuapp.com, onrender.com, r2.dev, 000webhostapp.com.
- `shorteners`: bit.ly, tinyurl.com, t.co, goo.gl, is.gd, cutt.ly, rebrand.ly, ow.ly, shorturl.at, t.ly, s.id, rb.gy.
- `risky_tlds`: xyz, top, cfd, icu, buzz, cyou, sbs, rest, click, monster, quest, lol, shop, online, site, live, info, support.
- `scam_keywords` (≥4 harf, ASCII): odeme, borc, ceza, iade, sorgu, giris, guncelle, dogrulama, onay, takip, destek, musteri, guvenlik, hesap, aidat, tahsilat.

- [ ] **Step 1: Write the failing test** `crates/vigil-core/tests/vault.rs`:
  - `vault_loads_and_is_consistent`:
    - resmi ikinci düzeylerin 6'sı mevcut, ≥50 marka, ≥100 TR domain, marka id'leri benzersiz;
    - `ptt` markası `ptt.gov.tr` resmi domainine ve `ptt` exact anahtarına sahip;
    - tüm anahtarlar küçük harf ASCII; fuzzy ⇒ len ≥5; substring ⇒ len ≥5;
    - `github.io` ve `docs.google.com` platform listesinde, `bit.ly` kısaltıcıda, `xyz` riskli TLD'de;
    - tüm scam kelimeleri ≥4 harf;
    - `version.len() == 12`.
  - `every_reason_code_has_text`: spec §6.3 + §6.4'teki 21 kodun (`ALLOWLISTED` dahil) hepsi `reason_texts`'te.
  - `with_tranco_adds_domains`.
- [ ] **Step 2: Run** `cargo test -p vigil-core --test vault` · Expected: derleme hatası veya FAIL.
- [ ] **Step 3: Implement** veri dosyalarını ve `vault.rs`'yi yaz. `.gitignore`: `target/`, `node_modules/`, `extension/dist/`, `extension/src/wasm/`, `brand-vault/tranco/`, `extension/src/generated/`, `__pycache__/`.
- [ ] **Step 4: Run** aynı komut · Expected: 3 passed.
- [ ] **Step 5: Commit** `feat(core): workspace, brand-vault verisi ve Vault`.

---

### Task 2: Sözleşme dokümanları + FEATURE_DICTIONARY

**Files:**
- Create: `docs/FEATURE_DICTIONARY.v1.json`, `docs/API.md`, `docs/ARCHITECTURE.md`, `docs/THREAT_MODEL.md`
- Test: `crates/vigil-core/tests/feature_dictionary.rs`

**Interfaces:** Dosya biçimi `{"version":"1","sha256":"<features dizisinin kanonik JSON sha256'sı>","features":[{"name","index","type","range","source","phase","description"}]}`. Kanonik JSON tanımı: `serde_json::to_string` ile, her nesne anahtarları alfabetik (`BTreeMap`), boşluksuz.

- [ ] **Step 1: Test** `feature_dictionary_contract`:
  - 35 ≤ öznitelik sayısı ≤ 45;
  - index'ler `0..n`, adlar benzersiz;
  - type ∈ {bool, int, float, category}, source ∈ {url, dom, tls, visual}, phase ∈ {1, 3, 4};
  - sha256 tutuyor.
- [ ] **Step 2: Run** `cargo test -p vigil-core --test feature_dictionary` · Expected: FAIL.
- [ ] **Step 3: Write docs.**
  - Sözlük: spec §6.5.
  - `API.md`: spec §6.2, örnekler, hata kodları (403/413/422).
  - `ARCHITECTURE.md`: core/daemon/wasm/eklenti veri akışı ve ROADMAP'e bağlantı.
  - `THREAT_MODEL.md` şu sınırları içerir:
    - MV3 bekletemez (sahte sayfa kısa süre görünebilir);
    - çevrimdışı DOM skorlaması yok;
    - desenle sonradan yakalanan değeri sayfa scripti okumuş olabilir;
    - Tranco'da kötü domain bulunabilir;
    - JS `fetch` gönderimi `submit` olayını atlar (odak kalkanı karşılar);
    - localhost'a gelen istekler (Origin/Host koruması).
- [ ] **Step 4: Run** · Expected: PASS.
- [ ] **Step 5: Commit** `docs: API, mimari, tehdit modeli ve öznitelik sözlüğü v1`.

---

### Task 3: URL ayrıştırma + allowlist

**Files:**
- Create: `crates/vigil-core/src/url_parse.rs`, `src/allowlist.rs`
- Test: `crates/vigil-core/tests/url_parse.rs`, `tests/allowlist.rs`

**Interfaces:**
- Consumes: `Vault` (Task 1).
- Produces:
  - `struct ParsedUrl { scheme: String, host: String, host_unicode: String, port: Option<u16>, has_userinfo: bool, is_ip: bool, is_local: bool, registrable_domain: String, suffix: String, labels: Vec<String>, subdomain_labels: Vec<String> }`
    - `labels` = public suffix hariç tüm host etiketleri (ASCII).
    - `is_local` = loopback, özel veya link-local IP ya da tam `localhost`.
  - `fn parse_url(raw: &str) -> Option<ParsedUrl>`: yalnızca http/https.
  - `fn hosting_platform_of<'a>(host: &str, v: &'a Vault) -> Option<&'a str>`: `host == p || host.ends_with(".{p}")`.
  - `enum AllowSource { TrOfficial, OfficialSuffix, BrandOfficial, Global, Tranco }` (`as_str()` → `tr_official` vb.)
  - `fn match_allowlist(p: &ParsedUrl, v: &Vault) -> Option<AllowSource>`

**Kararlar:**
- `url::Url::parse` WHATWG kurallarını uygular; ondalık IP'yi tarayıcı gibi çözer.
- `psl::domain_str`/`suffix_str` özel bölüm dahil kullanılır.
- Listede olmayan TLD'de son etiket suffix sayılır (`x.odeme-panel.localhost` → kayıtlı `odeme-panel.localhost`). Crate davranışı testle sabitlenir; gerekirse elle uygulanır.
- `host_unicode`: `idna::domain_to_unicode`.
- `match_allowlist` sırası:
  1. platform altındaysa veya kayıtlı domain kısaltıcıysa `None`;
  2. tr_domains;
  3. official_suffixes (`suffix`'e ya da kayıtlı domainin sonuna eşit);
  4. marka resmi domainleri;
  5. global;
  6. tranco.

- [ ] **Step 1: Tests:**
  - `normalization_equivalence`: `"HTTPS://PTT-Odeme-TR.XYZ.:443/x"` ve `"https://ptt-odeme-tr.xyz/x"` aynı host/registrable.
  - `parse_basics`:
    - `javascript:` ve `chrome://` → `None`;
    - `http://[::1]:8000/` ve `http://localhost:5173` → `is_local`;
    - `http://134744072/` → `is_ip`, host `8.8.8.8`, `!is_local`;
    - `hgs.ptt.gov.tr.odeme-panel.cfd` → subdomain `[hgs,ptt,gov,tr]`, registrable `odeme-panel.cfd`;
    - `a.b.odeme-panel.localhost` → registrable `odeme-panel.localhost`;
    - `ptt-borc.github.io` → registrable `ptt-borc.github.io`;
    - `https://user@evil.com/` → `has_userinfo`.
  - `allowlist_cases`:
    - `hgsmusteri.ptt.gov.tr` ve `www.turkiye.gov.tr` (`OfficialSuffix`) → `Some`;
    - `www.garantibbva.com.tr` → `Some`;
    - `docs.google.com/forms/x`, `bit.ly/x`, `ptt-odeme-tr.xyz` → `None`.
- [ ] **Step 2: Run** `cargo test -p vigil-core` · Expected: yeni testler FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** · Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): URL ayrıştırma ve allowlist`.

---

### Task 4: Lexical sinyaller + skorlama + url_cases

**Files:**
- Create: `crates/vigil-core/src/scoring.rs`, `src/lexical.rs`, `testdata/url_cases.json`
- Test: `crates/vigil-core/tests/lexical.rs`, `tests/url_cases.rs`

**Interfaces:**
- Consumes: Task 1, Task 3.
- Produces:
  - `fn weight(code: &str) -> f64`: spec §6.3 ve §6.4'teki 20 kod, değerler aynen.
  - `struct Signal { code: &'static str, detail: Option<String>, weight: f64 }` + `fn reason(&self) -> String`.
  - `enum VerdictKind { Allow, Warn, Block }` (serde `UPPERCASE`).
  - `struct Verdict { verdict: VerdictKind, score: f64, reasons: Vec<String>, host: String, registrable_domain: String, matched_brand: Option<String> }` (Serialize/Deserialize).
  - `fn combine(signals: &[Signal]) -> f64`, `fn decide(score: f64) -> VerdictKind`.
  - `fn make_verdict(p: &ParsedUrl, signals: Vec<Signal>, matched_brand: Option<String>) -> Verdict`.
  - `fn allow_verdict(p: &ParsedUrl, src: AllowSource) -> Verdict`: skor 0, reason `ALLOWLISTED:<src>`.
  - `fn fold(s: &str, v: &Vault) -> String`: Türkçe katlama + küçük harf.
  - `fn homoglyph_candidates(s: &str, v: &Vault, cap: usize /*16*/) -> Vec<String>`: uzun anahtar önce, belirsiz karakterlerde kartezyen, girdinin kendisi hariç.
  - `fn url_signals(p: &ParsedUrl, v: &Vault) -> (Vec<Signal>, Option<String>)`.
  - `fn analyze_url(raw: &str, v: &Vault) -> Option<Verdict>`: allowlist'te `allow_verdict`.
  - `lib.rs` yeniden ihraç eder: `analyze_url`, `Verdict`, `VerdictKind`, `Vault`.
- Produces `testdata/url_cases.json`: `{"version":"1","cases":[{"url","expect","must_include":[prefix...],"needs_tranco":false}]}`. En az 40 örnek; spec §6.3'teki beklenen kararların hepsi dahil.

**Marka algoritması:** spec §6.3'ün aynısı.
- LOOKALIKE için `host_unicode` etiketleri kullanılır (Kiril orada görünür).
- FUZZY: `strsim::levenshtein ≤ 1` veya `strsim::jaro_winkler ≥ 0.92`. Yalnızca ≥4 harfli parçalara uygulanır ve ham veya lookalike eşleşme yoksa denenir.

**Diğer sinyaller:**
- `MIXED_SCRIPT`: bir unicode etikette Latin ile Cyrillic veya Greek bir arada (`unicode-script`).
- `IDN_DOMAIN`: `xn--` var ama MIXED_SCRIPT yok.
- `IP_HOST`: `is_ip && !is_local`.
- `SUSPICIOUS_TLD`: detail `.tld`, suffix'in son etiketi.
- `EXCESSIVE_SUBDOMAINS`: ≥4 alt etiket.
- `SCAM_KEYWORD`: birleşik etikette substring; listedeki ilk eşleşen.
- `HOSTED_ON_SHARED_PLATFORM`, `URL_SHORTENER`, `LONG_HOST` (>50).
- `is_local` hostlar hiç sinyal üretmez.

- [ ] **Step 1: Tests** (`tests/lexical.rs`):
  - `combine_and_decide`: [0.55, 0.15, 0.20] → 0.69; `decide(0.30)=Allow`, `0.31=Warn`, `0.65=Warn`, `0.66=Block`.
  - `brand_precedence`:
    - `ptt-odeme-tr.xyz` → `reasons[0]=="BRAND_IMPERSONATION:ptt"`, LOOKALIKE yok;
    - `g00gle.com` → `reasons==["BRAND_LOOKALIKE:google"]`, Block;
    - `"https://" + idna("рtt-borc") + ".com/"` (ilk harf Kiril) → `reasons[0]=="BRAND_LOOKALIKE:ptt"`, `MIXED_SCRIPT` içerir, Block.
  - `no_false_brand_on_generic_words`: `garantiliurun.com`, `aptteknik.com` → Allow.
  - `local_dev_hosts_silent`: `127.0.0.1:3000`, `localhost:5173`, `192.168.1.10` → Allow, reasons boş.
  - `lexical_speed`: url_cases ×25 için ortalama < 2 ms.
  - `jaro_winkler_pinned`: `strsim::jaro_winkler("martha","marhta") ≈ 0.9611`.
  - `tests/url_cases.rs`: her `needs_tranco=false` örneğin kararı ve `must_include` önekleri tutuyor.
- [ ] **Step 2: Run** `cargo test -p vigil-core` · Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** · Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): lexical sinyaller, skorlama ve URL örnekleri`.

---

### Task 5: DOM kuralları

**Files:**
- Create: `crates/vigil-core/src/dom_rules.rs`
- Test: `crates/vigil-core/tests/dom_rules.rs`

**Interfaces:**
- Consumes: Task 3–4.
- Produces:
  - `struct DomSignals { has_card_field, has_cvv_field, has_expiry_field, has_tckn_field, has_sms_code_field, has_password_field, form_action_external, is_https: bool, brand_hits: Vec<String> }`
    - `#[serde(deny_unknown_fields)]`;
    - `fn validate(&self) -> Result<(), String>`: `brand_hits` ≤20 öğe, her biri ≤40 karakter.
  - `fn dom_signals(p: &ParsedUrl, s: &DomSignals, v: &Vault) -> Vec<Signal>`.
  - `fn analyze_dom(url: &str, s: &DomSignals, v: &Vault) -> Option<Verdict>`: allowlist'te `allow_verdict`; değilse URL ve DOM sinyalleri tek `make_verdict`'te birleşir.
- Kurallar: spec §6.4. `brand_hits` önce bilinmeyen id'lerden ve kayıtlı domaini o markanın resmi domaini olan markalardan arındırılır.

- [ ] **Step 1: Tests:**
  - `card_form_on_unknown_shop_warns`: `kucukdukkan-ornek.com`, card → Warn, `CARD_FORM_ON_UNTRUSTED_DOMAIN`.
  - `brand_password_blocks_on_lookalike_page`: `ziraat-giris.xyz`, password + `["ziraat"]` → Block, `PASSWORD_FORM_WITH_BRAND:ziraat`.
  - `plain_password_unknown_site_allows`: `kucukforum-ornek.com`, password → Allow.
  - `allowlisted_ignores_dom`: `www.garantibbva.com.tr`, card + garanti → Allow.
  - `own_brand_not_mismatch`: `hgsmusteri.ptt.gov.tr`, card + ptt → Allow.
  - `extra_field_rejected`: `{"card_value":"4111"}` içeren JSON `serde_json::from_str::<DomSignals>` → Err.
  - `brand_hits_limits`: 21 öğe → `validate` Err.
- [ ] **Step 2: Run** `cargo test -p vigil-core` · Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** · Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): DOM sinyal kuralları`.

---

### Task 6: Daemon (axum) + korumalar + önbellek + ağsızlık testi

**Files:**
- Create: `crates/vigil-daemon/Cargo.toml`, `src/main.rs`, `src/lib.rs`, `src/config.rs`, `src/guard.rs`, `src/cache.rs`, `src/routes.rs`
- Test: `crates/vigil-daemon/tests/api.rs`, `crates/vigil-core/tests/no_network.rs`

**Interfaces:**
- Consumes: `analyze_url`, `analyze_dom`, `DomSignals`, `Vault` (Task 1–5).
- Produces:
  - `struct Settings { port: u16 /*8765*/, allowed_extension_ids: Vec<String>, dev_allow_no_origin: bool, debug_log_urls: bool }`, `Settings::from_env()`. Adres alanı yok; dinleme hep `127.0.0.1`.
  - `fn build_app(settings: Settings, vault: Arc<Vault>) -> axum::Router`
  - `fn load_tranco(path: &Path) -> HashSet<String>`: dosya yoksa boş küme. Yol `brand-vault/tranco/tranco_top100k.txt`, `VIGIL_TRANCO_PATH` ile değişebilir.
  - `struct TtlCache<V>`: `new(cap, ttl)`, `get(&str) -> Option<V>`, `insert(String, V)` (`lru` + `Instant`).
  - İstek tipleri: `UrlCheckRequest { url: String /*≤4096*/, source: Option<Source> }`, `DomCheckRequest { url, signals: DomSignals }`, ikisi de `deny_unknown_fields`.
  - Yanıt: `CheckResponse { #[serde(flatten)] verdict: Verdict, rules_version: String, latency_ms: f64 }`.
  - `main`: `tokio::net::TcpListener::bind(("127.0.0.1", port))`, `tracing` ile log.

**Davranış:**
- Katman sırası: Host kontrolü (403) → `RequestBodyLimitLayer(16384)` (413) → `/v1/*` Origin kontrolü (regex `^chrome-extension://[a-p]{32}$`, varsa ID listesi; değilse 403, dev bayrağı hariç).
- CORS izinli origin'i yansıtır.
- `analyze_*` `None` döndürür veya URL çok uzunsa 422.
- `/v1/check/url` önbellekli, `/v1/check/dom` önbelleksiz.
- Log yalnızca verdict ve latency yazar.

- [ ] **Step 1: Tests** (`tower::ServiceExt::oneshot`):
  - `health_ok`: `mode=="heuristic"`.
  - `check_url_block`: `ptt-odeme-tr.xyz` → 200, BLOCK, `rules_version.len()==12`.
  - `wrong_host_403`.
  - `web_origin_403`: `https://evil.com`.
  - `missing_origin_403`.
  - `dev_flag_allows_no_origin`.
  - `rejects_oversize_and_extra_fields`: 5000 karakter URL → 422; 20000 baytlık gövde → 413; `javascript:alert(1)` → 422; `signals` içinde `card_value` → 422.
  - `urls_not_logged`: `tracing` test yazıcısıyla `gizli-ornek-adres` log çıktısında yok.
  - `no_network.rs`: `cargo tree -p vigil-core -e normal` çıktısında `hyper|reqwest|tokio|ureq|curl|socket2` yok (`std::process::Command`).
- [ ] **Step 2: Run** `cargo test --workspace` · Expected: yeni testler FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test --workspace` · Expected: PASS. Duman testi:
  - `cargo run -p vigil-daemon` arka planda çalışırken: `curl -s -H "Host: 127.0.0.1:8765" http://127.0.0.1:8765/health` → `"status":"ok"`.
  - `curl` + `Origin: chrome-extension://aaaa…` ile `ptt-odeme-tr.xyz` → BLOCK.
  - Ardından yalnızca başlatılan süreç durdurulur.
- [ ] **Step 5: Commit** `feat(daemon): axum servisi, host/origin koruması ve önbellek`.

---

### Task 7: vigil-wasm + eklenti iskeleti + Luhn/TCKN

**Files:**
- Create: `crates/vigil-wasm/Cargo.toml` (`crate-type = ["cdylib","rlib"]`), `src/lib.rs`, `tests/web.rs`
- Create: `extension/package.json`, `tsconfig.json`, `vite.config.ts`, `vite.content.config.ts`, `vitest.config.ts`, `manifest.json`, `scripts/gen_tranco.mjs`
- Create: `extension/src/lib/types.ts`, `extension/src/lib/core.ts`, `extension/src/lib/luhn.ts`, `extension/src/lib/tckn.ts`
- Test: `extension/tests/luhn_tckn.test.ts`

**Interfaces:**
- `vigil-wasm` (wasm-bindgen):
  - `init_tranco(domains: Vec<String>)`;
  - `check_url(url: &str) -> JsValue`: `Verdict` ya da `null`;
  - `is_trusted_host(url: &str) -> bool`: allowlist eşleşmesi;
  - `rules_version() -> String`.
- `extension/src/lib/core.ts`:
  - `initCore(): Promise<void>`: `src/wasm/vigil_wasm.js` + `generated/tranco10k.json`;
  - `checkUrlOffline(url: string): Verdict | null` (`source:"offline"` eklenir);
  - `isTrustedHost(url: string): boolean`.
- `types.ts`:
  - `VerdictKind`;
  - `Verdict { verdict; score; reasons: string[]; host; registrable_domain; matched_brand: string|null; source: "daemon"|"offline" }`;
  - `DomSignals` (Task 5 alanlarıyla birebir);
  - `FieldKind = "CARD"|"CVV"|"EXPIRY"|"TCKN"|"SMS_CODE"|"PASSWORD"`.
- `luhn.ts`: `isLuhnValid(digits)`, `looksLikeCard(value)` (boşluk ve tire atılır, 13–19 hane).
- `tckn.ts`: `isValidTckn(value)`:
  - 11 hane, ilk hane ≠ 0;
  - 10. hane = (tek konumlar toplamı × 7 − çift konumlar toplamı) mod 10;
  - 11. hane = ilk 10 hanenin toplamı mod 10.
- Build:
  - `npm run wasm` = `wasm-pack build ../crates/vigil-wasm --target web --out-dir ../../extension/src/wasm --release`;
  - `prebuild`: wasm + gen_tranco;
  - `vite build`: background ES modül + popup/blocked HTML;
  - `vite build -c vite.content.config.ts`: content IIFE tek dosya;
  - manifest ve `.wasm` `dist/`'e kopyalanır.
- Manifest:
  - MV3, `permissions: ["webNavigation","storage","tabs","alarms"]`, `host_permissions: ["http://127.0.0.1:8765/*"]`;
  - `background: {service_worker:"background.js", type:"module"}`;
  - `content_security_policy.extension_pages: "script-src 'self' 'wasm-unsafe-eval'; object-src 'self'"`;
  - content script `matches: ["http://*/*","https://*/*"]`, `all_frames`, `document_start`;
  - `action.default_popup: "popup.html"`.

- [ ] **Step 1: Tests:**
  - `luhn_tckn.test.ts`:
    - `looksLikeCard("4111 1111 1111 1111")` true; `"…1112"` false;
    - `isValidTckn("10000000146")` true; `"10000000147"` false; `"01234567890"` false.
  - `crates/vigil-wasm/tests/web.rs` (`wasm_bindgen_test`, node): `check_url("https://ptt-odeme-tr.xyz/")` BLOCK; `is_trusted_host("https://www.ptt.gov.tr/")` true.
- [ ] **Step 2: Run** `cd extension; npm install; npm test` ve `wasm-pack test --node crates/vigil-wasm` · Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** aynı komutlar ve `npm run build` · Expected: PASS. `extension/dist/` şunları içerir: `manifest.json, background.js, content.js, popup.html, blocked.html, *.wasm`.
- [ ] **Step 5: Commit** `feat(wasm,extension): WASM çekirdek ve MV3 iskeleti`.

---

### Task 8: Form kalkanı (content script)

**Files:**
- Create: `extension/src/shield/field_classifier.ts`, `src/shield/policy.ts`, `src/ui/block_overlay.ts`, `src/ui/reasons.ts`, `src/content.ts`
- Test: `extension/tests/field_classifier.test.ts`, `policy.test.ts`, `content_shield.test.ts`

**Interfaces:**
- Consumes: Task 7.
- Produces:
  - `classifyField(el): FieldKind | null`: sıra `autocomplete` → `type=password` → ad/id/placeholder/aria-label/`<label>` metni.
    - Desenler katlanmış metin üzerinde çalışır: kart/card/kredi; cvv/cvc/guvenlik kodu; skt/son kullanma/exp; tc/t.c./kimlik/tckn; sms/dogrulama kodu/onay kodu/otp/tek kullanimlik.
  - `classifyValue(value): "CARD" | "TCKN" | null`.
  - `findBrandHits(doc): string[]`: title, h1–h3, `img[alt|title]`; en fazla 300 öğe ve 50.000 karakter. exact anahtar kelime sınırıyla, substring içerikte eşleşir. Marka verisi `brand-vault/brands.json` JSON import'u.
  - `collectSignals(doc, pageUrl): DomSignals`.
  - `shouldShield(kind, ctx: { trusted; passed; brandMismatch; urlScore }): boolean`:
    - trusted veya passed → false;
    - PASSWORD → `brandMismatch || urlScore >= 0.31`;
    - diğer türler → true.
  - `renderReasons(reasons, host): string[]`: en fazla 3 satır.
  - `showShieldOverlay({ host, lines, onLeave, onProceed(alwaysTrust) })`:
    - Shadow DOM, opak, `z-index: 2147483647`;
    - başlık "DUR!", butonlar "Bu sayfadan çık" ve "Riski anlıyorum, yine de devam et";
    - onay kutusu ve 5 sn geri sayım; "Bu siteye her zaman güven" kutusu.
- Mesajlar:
  - `{type:"IS_TRUSTED", url}` → `boolean`;
  - `{type:"GET_TAB_STATE"}` → `{trusted, passed, urlScore, verdict, reasons}`;
  - `{type:"DOM_SIGNALS", url, signals}`;
  - `{type:"GRANT_PASS", alwaysTrust}`.

**content.ts:**
- Çerçeve güvenilirse hiçbir şey yapmaz.
- `focusin` (capture): kalkan koşulu varsa alan `blur` edilir ve overlay açılır.
- `input` (capture): `classifyValue` eşleşirse alan temizlenir ve overlay açılır. Değer hiçbir yerde tutulmaz.
- `submit` (capture): koşul ya da WARN kilidi varsa `preventDefault` + overlay.
- Üst çerçeve `DOM_SIGNALS`'ı DOMContentLoaded'da ve MutationObserver'la (500 ms debounce) gönderir.

- [ ] **Step 1: Tests** (jsdom):
  - `classifies by autocomplete, type and Turkish labels`: cc-number→CARD, password→PASSWORD, "T.C. Kimlik No"→TCKN, "Son Kullanma Tarihi"→EXPIRY, "SMS doğrulama kodu"→SMS_CODE, name cvv2→CVV, kullanici_adi→null.
  - `approved password policy`: spec §7.3'teki 5 durum.
  - `observes late-added card field and shields on focus`: alan 600 ms sonra eklenir, focus edilir; shadow root'ta "DUR!" görünür.
  - `typed card value is cleared and never sent`: alan boşalır; `sendMessage` argümanlarında "4111" geçmez.
- [ ] **Step 2: Run** `npm test` · Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** · Expected: PASS.
- [ ] **Step 5: Commit** `feat(extension): canlı form kalkanı`.

---

### Task 9: Arka plan: gezinme, daemon istemcisi, durum

**Files:**
- Create: `extension/src/lib/daemon_client.ts`, `src/lib/state.ts`, `src/background.ts`
- Test: `extension/tests/chrome_fake.ts`, `daemon_client.test.ts`, `state.test.ts`, `background_flow.test.ts`

**Interfaces:**
- Consumes: Task 7–8.
- Produces:
  - `daemon_client`:
    - `checkUrl(url, source, timeoutMs = 300): Promise<Verdict|null>`;
    - `checkDom(url, signals, timeoutMs = 300)`;
    - `health(timeoutMs = 500): Promise<boolean>`;
    - `AbortController` kullanır; `isDaemonUp()===false` ise ağa çıkmaz.
  - `state`:
    - `isDaemonUp/setDaemonUp`;
    - `cacheGet/cacheSet` (10 dk);
    - `hasPass/grantPass(tabId, domain)` (30 dk, `tabs.onRemoved` ile silinir);
    - `isException/addException/removeException/listExceptions` (`storage.local`, yalnızca domain);
    - `putBlockRecord({url, host, reasons, score, tabId}): Promise<string>`, `getBlockRecord(id)`;
    - `setTabState/getTabState`.
  - `background.ts`: `handleNavigation(tabId, url, source)`.

**Akış:** spec §7.1.
- Sıra: istisna → izin → önbellek → daemon → `checkUrlOffline`.
- http/https dışı adresler ve eklenti URL'leri atlanır.
- BLOCK → `putBlockRecord` → `tabs.update(blocked.html?id=…)`.
- `DOM_SIGNALS` yalnızca frameId 0'dan kabul edilir; daemon yoksa hiçbir şey yapılmaz.
- `GRANT_PASS` gönderenin sekmesi ve domaini için izin verir; `alwaysTrust` ise istisna ekler. Engel sayfası `tabId` ve `domain` gönderir.
- `IS_TRUSTED` → `isTrustedHost || isException`.
- Sağlık: `onStartup`/`onInstalled` ve 1 dakikalık alarm. Daemon kapalıysa rozet "OFF" ve "Yerel Motor Kapalı".

- [ ] **Step 1: Tests:**
  - `daemon timeout falls back within 300ms`.
  - `daemonUp=false skips network`.
  - `BLOCK redirects to blocked.html without URL in query` (`/blocked\.html\?id=[\w-]+$/`).
  - `offline fallback blocks known-bad when daemon down` (core modülü sahte veya WASM node build).
  - `pass scope: same domain no loop, other domain checked`.
  - `non-http and extension pages ignored`.
  - `exceptions store domain only`.
- [ ] **Step 2: Run** `npm test` · Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `npm test` ve `npm run build` · Expected: PASS.
- [ ] **Step 5: Commit** `feat(extension): gezinme kontrolü, daemon istemcisi ve durum`.

---

### Task 10: Arayüz: engel sayfası, sarı şerit, popup

**Files:**
- Create: `extension/src/pages/blocked.html/.ts`, `src/ui/warn_banner.ts`, `src/popup/popup.html/.ts`
- Modify: `src/content.ts`
- Test: `extension/tests/ui.test.ts`

**Interfaces:**
- Produces: `showWarnBanner(lines: string[]): void`. Shadow DOM içinde, sabit üst şerit, kapatılabilir. "Bu sayfada hassas bilgi gönderimi kilitlendi" notu içerir.

**Engel sayfası:**
- `?id=` ile kaydı okur. "DUR!" başlığı, `renderReasons` satırları ve kalın host gösterilir.
- "Bu sayfadan çık": `history.length > 2` ise `history.go(-2)`, değilse `chrome.tabs.update({url:"chrome://newtab/"})`.
- "Devam et": onay kutusu ve 5 sn sonra aktif olur. Tıklanınca `GRANT_PASS` (tabId, domain, alwaysTrust) ardından `location.replace(rec.url)`.
- Kayıt yoksa yalnızca "çık" butonu gösterilir.

**Popup:**
- Daemon durumu: "Yerel motor çalışıyor" ya da "Yerel Motor Kapalı — temel koruma açık".
- Sekmenin kararı ve en fazla 3 gerekçe.
- İstisna listesi ve her biri için "Kaldır" butonu.

- [ ] **Step 1: Tests:**
  - `blocked page renders Turkish reasons and gated proceed`: host `hgs-borc-sorgu.xyz`; buton disabled başlar, kutu işaretlenip 5 sn geçince (fake timers) enabled olur.
  - `missing record shows only leave button`.
  - `warn banner is isolated in shadow DOM`.
  - `popup lists and removes exceptions`.
- [ ] **Step 2: Run** `npm test` · Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `npm test` ve `npm run build` · Expected: PASS.
- [ ] **Step 5: Commit** `feat(extension): engel sayfası, sarı şerit ve popup`.

---

### Task 11: Uçtan uca sayfalar + Tranco aracı + README

**Files:**
- Create: `testdata/pages/fake_hgs.html`, `fake_bank_login.html`, `plain_forum_login.html`, `card_shop.html`, `late_card_field.html`
- Create: `tools/fetch_tranco.py`, `tools/test_fetch_tranco.py`
- Modify: `README.md`

**Interfaces:**
- `extract_top(csv_text: str, n: int = 100_000) -> list[str]`: küçük harfe çevirir, yinelenenleri atar.
- `main()` indirip `brand-vault/tranco/tranco_top100k.txt` yazar. **Bu görevde çalıştırılmaz**; Ahmet'e sorulur.

- [ ] **Step 1: Test:** `extract_top("1,google.com\n2,Example.COM\n3,google.com\n", 10) == ["google.com","example.com"]`.
- [ ] **Step 2: Run** `py -3.11 -m pytest tools -q` · Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Sayfalar:
    - `fake_hgs.html`: "HGS Borç Ödeme - PTT", kart/SKT/CVV alanları;
    - `fake_bank_login.html`: "Ziraat Bankası İnternet Şubesi", TCKN + şifre;
    - `plain_forum_login.html`: markasız, şifre alanı;
    - `card_shop.html`: markasız, kendi kart formu;
    - `late_card_field.html`: kart alanı 2 sn sonra eklenir.
  - README:
    - kurulum: `cargo build`, `cargo run -p vigil-daemon`, `cd extension; npm install; npm run build`;
    - Chrome'da `chrome://extensions` → Geliştirici modu → "Paketlenmemiş öğe yükle" → `extension/dist`;
    - sunucu: `py -3.11 -m http.server 8000 --bind 127.0.0.1 --directory testdata/pages`.
  - E2E kontrol listesi:
    1. `http://hgs.ptt.gov.tr.odeme-panel.localhost:8000/fake_hgs.html` → engel sayfası
    2. `http://ziraat-giris.localhost:8000/fake_bank_login.html` → sarı şerit; TCKN/şifre alanında kırmızı kalkan
    3. `http://kucukforum.localhost:8000/plain_forum_login.html` → şifre alanında sessiz
    4. `http://kucukdukkan.localhost:8000/card_shop.html` → kart alanında kalkan; devam ettikten sonra 30 dk sessiz
    5. `http://kucukdukkan.localhost:8000/late_card_field.html` → sonradan gelen alanda kalkan
    6. Daemon kapatılınca 1 dk içinde "OFF"; 1. adım çevrimdışı çekirdekle yine engellenir
- [ ] **Step 4: Run** tüm testler:
  - `cargo test --workspace`, `wasm-pack test --node crates/vigil-wasm`, `cd extension; npm test; npm run build`, `py -3.11 -m pytest tools -q` → hepsi PASS.
  - Daemon başlatılır, E2E 1–4 URL'lerinin kararı `curl` ile doğrulanır.
  - Tarayıcı E2E listesini Ahmet çalıştırır. Doğrulanamayan adımlar raporda açıkça belirtilir.
- [ ] **Step 5: Commit** `feat: E2E sayfaları, Tranco aracı ve çalıştırma rehberi`.
