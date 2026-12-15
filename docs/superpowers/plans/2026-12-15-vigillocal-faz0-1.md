# VigilLocal Faz 0 + Faz 1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Yerel FastAPI motoru (Katman 1 URL kuralları + DOM skorlaması) ve Chrome/Edge MV3 eklentisi (gezinme kontrolü, engel sayfası, sarı şerit, canlı form kalkanı, çevrimdışı kurallar) ile ilk çalışan VigilLocal MVP'si.

**Architecture:** Kurallar için veri `brand-vault/` JSON'larında tek kaynak; mantık Python (daemon) ve TypeScript (eklenti çevrimdışı modu) içinde ayrı yazılır, `testdata/url_cases.json` ile iki taraf aynı kararları vermeye zorlanır. Daemon yalnızca 127.0.0.1'de, yalnızca eklenti origin'inden istek kabul eder. Form kalkanı tamamen tarayıcı içinde, değerleri saklamadan çalışır.

**Tech Stack:** Python 3.11, FastAPI, uvicorn, pydantic v2, tldextract (paket içi PSL), rapidfuzz, idna, pytest, httpx · TypeScript, Vite, Vitest, jsdom, tldts, punycode, @types/chrome.

**Spec:** `docs/superpowers/specs/2026-12-15-vigillocal-faz0-1-design.md` (bu planda "spec §X" diye anılır; ağırlıklar, kodlar, eşikler oradan aynen alınır).

## Global Constraints

- Python ≥ 3.11 (`py -3.11`), Node 24; Windows yolları; komutlar repo kökünden çalışır.
- Daemon host her zaman `127.0.0.1`, port `8765`; başka host verilirse açılışta `ValueError`.
- Çalışma anında sıfır dış ağ bağlantısı; `tldextract` yalnızca `suffix_list_urls=()` ve önbelleksiz kullanılır. Tranco indirmesi yalnızca `tools/fetch_tranco.py` ile ve **kullanıcı onayıyla**.
- Form değerleri hiçbir yerde saklanmaz, loglanmaz, daemon'a gönderilmez; daemon şemaları `extra="forbid"`.
- Skor iki ondalığa yuvarlanır; `< 0.31` ALLOW, `0.31–0.65` WARN, `≥ 0.66` BLOCK.
- Skor formülü: `1 − Π(1 − w)`; her sinyal kodu en fazla bir kez; marka ailesinden yalnızca en güçlü tek sinyal (spec §6.3).
- `reasons[]` biçimi `"KOD"` veya `"KOD:detay"`; sıra: ağırlığa göre azalan, eşitse koda göre alfabetik.
- Varsayılan logda URL yok (`VIGIL_DEBUG_LOG_URLS=1` hariç); uvicorn `access_log=False`.
- Arayüz metinleri sade Türkçe; gerekçe metinleri yalnızca `brand-vault/reason_texts_tr.json`'dan gelir.
- Allowlist'e yalnızca resmi olduğundan emin olunan domain girer: eksik domain = fazladan uyarı, yanlış domain = koruma deliği.
- Her commit mesajı `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` satırıyla biter.

## Review Focus

1. **Garip yazılmış URL'ler** (`HTTPS://PTT-Odeme-TR.XYZ.:443/x`, sondaki nokta, büyük harf, port) → normalize hâliyle aynı karar. Test: Task 3 `test_normalization_equivalence`.
2. **Bozuk/aşırı uzun istekler** (geçersiz URL, 5000 karakter URL, 20 KB gövde, şemada fazladan `value` alanı) → 422/413, daemon çökmez. Test: Task 6 `test_rejects_oversize_and_extra_fields`.
3. **Yavaş veya kapalı daemon** → eklenti 300 ms sonra çevrimdışı kurala düşer, gezinme takılmaz; daemon kapalı işaretlendikten sonra her gezinmede 300 ms beklenmez. Test: Task 9 `daemon_client` zaman aşımı ve `daemonUp=false` atlama testleri.
4. **Sonradan eklenen kart alanı** (SPA'lar, adım adım ödeme formları) → MutationObserver yeni alanı sınıflar, odakta kalkan çıkar; çok büyük DOM'da tarama sınırlı kalır. Test: Task 8 `observes late-added card field`.
5. **Geçiş izni sonrası yönlendirme** → aynı domainde tekrar engel döngüsü yok, başka domaine geçince kontrol normal sürer; `chrome://`, `file://`, eklenti sayfaları hiç kontrol edilmez. Test: Task 9 `pass scope` testleri.

---

### Task 1: İskelet + brand-vault verisi + vault yükleyici

**Files:**
- Create: `.gitignore`, `README.md`
- Create: `brand-vault/tr_allowlist.json`, `global_allowlist.json`, `brands.json`, `homoglyphs.json`, `risky_tlds.json`, `shorteners.json`, `hosting_platforms.json`, `scam_keywords.json`, `reason_texts_tr.json`
- Create: `daemon/pyproject.toml`, `daemon/app/__init__.py`, `daemon/app/core/__init__.py`, `daemon/app/core/vault.py`
- Test: `daemon/tests/test_vault.py`

**Interfaces:**
- Produces (Python, `app.core.vault`):
  - `Keyword(text: str, mode: Literal["exact_token","substring"], fuzzy: bool)` frozen dataclass
  - `Brand(id: str, name: str, official_domains: tuple[str, ...], keywords: tuple[Keyword, ...])`
  - `Vault(version: str, official_suffixes: frozenset[str], tr_domains: frozenset[str], global_domains: frozenset[str], tranco: frozenset[str], brands: tuple[Brand, ...], homoglyphs: dict[str, tuple[str, ...]], risky_tlds: frozenset[str], shorteners: frozenset[str], hosting_platforms: tuple[str, ...], scam_keywords: tuple[str, ...], reason_texts: dict[str, str])`
  - `load_vault(root: Path | None = None, tranco_path: Path | None = None) -> Vault` — `root` yoksa `VIGIL_VAULT_DIR` ya da `Path(__file__).resolve().parents[3] / "brand-vault"`; Tranco dosyası yoksa boş küme. `version` = JSON dosyalarının (alfabetik sırayla) sha256'sının ilk 12 hanesi.
- Produces (veri biçimleri, TS de aynısını okur):
  - `tr_allowlist.json`: `{"version":"1","official_suffixes":[...],"domains":[{"domain":"ptt.gov.tr","category":"gov|bank|cargo|payment|ecommerce|telecom|other"}]}`
  - `brands.json`: `{"version":"1","brands":[{"id","name","official_domains":[...],"keywords":[{"text","mode","fuzzy"}]}]}`
  - `homoglyphs.json`: `{"version":"1","turkish_fold":{"ı":"i","ş":"s","ğ":"g","ü":"u","ö":"o","ç":"c","İ":"i"},"map":{"0":["o"],"1":["l","i"],"3":["e"],"5":["s"],"@":["a"],"rn":["m"],"vv":["w"],"а":["a"],"е":["e"],"о":["o"],"р":["p"],"с":["c"],"х":["x"],"у":["y"],"і":["i"]}}` (Kiril karşılıkları en az bunlar)
  - `risky_tlds.json` `{"version","tlds":[...]}` (noktasız: `xyz, top, cfd, icu, buzz, cyou, sbs, rest, click, monster, quest, lol, shop, online, site, live, info, support`); `shorteners.json` / `hosting_platforms.json` `{"version","domains":[...]}`; `scam_keywords.json` `{"version","keywords":[...]}`; `reason_texts_tr.json` `{"version","texts":{"KOD":"şablon"}}` — şablon değişkenleri `{host}`, `{brand}`, `{detail}`.

- [ ] **Step 1: Write the failing test** — `daemon/tests/test_vault.py`

```python
def test_vault_loads_and_is_consistent():
    v = load_vault()
    assert {"gov.tr","pol.tr","tsk.tr","edu.tr","bel.tr","k12.tr"} <= v.official_suffixes
    assert len(v.brands) >= 50 and len(v.tr_domains) >= 100
    ids = [b.id for b in v.brands]; assert len(ids) == len(set(ids))
    ptt = next(b for b in v.brands if b.id == "ptt")
    assert "ptt.gov.tr" in ptt.official_domains
    assert any(k.text == "ptt" and k.mode == "exact_token" for k in ptt.keywords)
    for b in v.brands:
        for k in b.keywords:
            assert k.text == k.text.lower() and k.text.isascii()
            assert not (k.fuzzy and len(k.text) < 5)
            if k.mode == "substring": assert len(k.text) >= 5
    assert "github.io" in v.hosting_platforms and "docs.google.com" in v.hosting_platforms
    assert "bit.ly" in v.shorteners and "xyz" in v.risky_tlds
    assert all(len(k) >= 4 for k in v.scam_keywords)
    assert len(v.version) == 12

def test_every_reason_code_has_text():
    codes = {"ALLOWLISTED","BRAND_LOOKALIKE","BRAND_IMPERSONATION","MIXED_SCRIPT","BRAND_FUZZY",
             "AT_SIGN_IN_URL","IP_HOST","SUSPICIOUS_TLD","EXCESSIVE_SUBDOMAINS","SCAM_KEYWORD",
             "HOSTED_ON_SHARED_PLATFORM","URL_SHORTENER","LONG_HOST","IDN_DOMAIN","INSECURE_FORM",
             "CARD_FORM_ON_UNTRUSTED_DOMAIN","PASSWORD_FORM_WITH_BRAND","TCKN_FORM_ON_UNTRUSTED_DOMAIN",
             "BRAND_CONTENT_MISMATCH","SMS_CODE_FORM_ON_UNTRUSTED_DOMAIN","FORM_ACTION_EXTERNAL"}
    assert codes <= set(load_vault().reason_texts)

def test_missing_tranco_is_empty(tmp_path):
    assert load_vault(tranco_path=tmp_path / "yok.txt").tranco == frozenset()
```

- [ ] **Step 2: Kur ve testin düştüğünü gör**

Run: `py -3.11 -m venv daemon/.venv` ardından `daemon/.venv/Scripts/python -m pip install -e "daemon[dev]"` ardından `daemon/.venv/Scripts/python -m pytest daemon/tests/test_vault.py -q`
Expected: FAIL (`load_vault` yok). `pyproject.toml`: `fastapi>=0.115, uvicorn>=0.30, pydantic>=2.7, tldextract>=5.1, rapidfuzz>=3.9, idna>=3.7`; `[dev]`: `pytest>=8, httpx>=0.27`.

- [ ] **Step 3: Veri dosyalarını ve `load_vault`'u yaz**

Veri içeriği kuralları:
- `tr_allowlist.domains` ≥100: 20+ banka/katılım bankası (ziraatbank.com.tr, isbank.com.tr, garantibbva.com.tr, akbank.com, yapikredi.com.tr, vakifbank.com.tr, halkbank.com.tr, qnb.com.tr, denizbank.com, teb.com.tr, ing.com.tr, enpara.com, kuveytturk.com.tr…), kargo (yurticikargo.com, araskargo.com.tr, mngkargo.com.tr, suratkargo.com.tr, hepsijet.com…), ödeme (iyzico.com, paytr.com, bkm.com.tr, param.com.tr, papara.com…), e-ticaret (trendyol.com, hepsiburada.com, n11.com, sahibinden.com, amazon.com.tr, ciceksepeti.com, yemeksepeti.com, getir.com…), telekom (turkcell.com.tr, vodafone.com.tr, turktelekom.com.tr). `gov.tr` altındakiler suffix ile zaten kapsanır, listeye yazılmaz.
- `brands.json` ≥50: spec §6.3 eşleşme kuralları. Kısa/genel anahtarlar `exact_token` (`ptt`, `hgs`, `kgm`, `bkm`, `qnb`, `teb`, `apple`, `garanti`); ayırt edici olanlar `substring` (`edevlet`, `hepsiburada`, `trendyol`, `sahibinden`, `garantibbva`, `yapikredi`, `ziraatbank`, `isbank`, `akbank`, `vakifbank`, `halkbank`, `denizbank`, `paypal`, `netflix`, `microsoft`, `yurticikargo`, `araskargo`, `mngkargo`); ≥5 karakterlilerde `fuzzy: true`. `turkiye`, `ing`, `banka` gibi genel kelimeler anahtar olamaz. Sonraki görevlerin testlerinin dayandığı zorunlu id'ler: `ptt` (anahtar `ptt` exact), `hgs` (`hgs` exact), `edevlet`, `ziraat` (`ziraat` exact + `ziraatbank` substring), `garanti` (`garanti` exact + `garantibbva` substring), `google` (`google` substring, fuzzy). Global: google, microsoft, apple, netflix, paypal, amazon, facebook/meta, instagram, whatsapp, binance.
- `hosting_platforms` (host soneki olarak eşleşir): github.io, web.app, firebaseapp.com, pages.dev, workers.dev, netlify.app, vercel.app, glitch.me, blogspot.com, wixsite.com, weebly.com, sites.google.com, docs.google.com, forms.gle, ngrok.io, ngrok-free.app, herokuapp.com, onrender.com, r2.dev, 000webhostapp.com.
- `shorteners`: bit.ly, tinyurl.com, t.co, goo.gl, is.gd, cutt.ly, rebrand.ly, ow.ly, shorturl.at, t.ly, s.id, rb.gy.
- `scam_keywords` (≥4 harf, ASCII): odeme, borc, ceza, iade, sorgu, giris, guncelle, dogrulama, onay, takip, destek, musteri, guvenlik, hesap, aidat, tahsilat.

- [ ] **Step 4: Testleri çalıştır** — Run: `daemon/.venv/Scripts/python -m pytest daemon/tests/test_vault.py -q` · Expected: 3 passed.

- [ ] **Step 5: Commit** — `.gitignore` içinde: `daemon/.venv/`, `__pycache__/`, `node_modules/`, `extension/dist/`, `brand-vault/tranco/`, `extension/src/generated/`. Mesaj: `feat(vault): brand-vault verisi ve yükleyici`.

---

### Task 2: Sözleşme dokümanları + FEATURE_DICTIONARY

**Files:**
- Create: `docs/FEATURE_DICTIONARY.v1.json`, `docs/API.md`, `docs/ARCHITECTURE.md`, `docs/THREAT_MODEL.md`
- Test: `daemon/tests/test_feature_dictionary.py`

**Interfaces:**
- Produces: sözlük biçimi `{"version":"1","sha256":"<features dizisinin kanonik JSON sha256'sı>","features":[{"name","index","type","range","source","phase","description"}]}` (spec §6.5).

- [ ] **Step 1: Write the failing test**

```python
def test_feature_dictionary_contract():
    d = json.loads(Path("docs/FEATURE_DICTIONARY.v1.json").read_text("utf-8"))
    f = d["features"]
    assert 35 <= len(f) <= 45
    assert [x["index"] for x in f] == list(range(len(f)))
    assert len({x["name"] for x in f}) == len(f)
    assert {x["type"] for x in f} <= {"bool","int","float","category"}
    assert {x["source"] for x in f} <= {"url","dom","tls","visual"}
    assert {x["phase"] for x in f} <= {1,2,3}
    canon = json.dumps(f, ensure_ascii=False, sort_keys=True, separators=(",",":"))
    assert d["sha256"] == hashlib.sha256(canon.encode()).hexdigest()
```

- [ ] **Step 2: Run** `daemon/.venv/Scripts/python -m pytest daemon/tests/test_feature_dictionary.py -q` · Expected: FAIL (dosya yok).
- [ ] **Step 3: Dokümanları yaz.** Sözlük: spec §6.5 listesi. `API.md`: spec §6.2 uçları, istek/yanıt örnekleri, hata kodları (403 origin/host, 413, 422). `ARCHITECTURE.md`: Faz 0/1 bileşenleri ve veri akışı. `THREAT_MODEL.md`: en az şu sınırlar — MV3 sayfayı bekletemez (kısa görünme), çevrimdışı DOM skorlaması yok, desenle sonradan yakalanan değeri sayfa scripti zaten okumuş olabilir, Tranco'da kötü domain bulunabilir, JS ile `fetch` gönderimi `submit` olayını atlar (odak kalkanı bunu karşılar), localhost'a gelen istekler (Origin/Host koruması).
- [ ] **Step 4: Run** aynı komut · Expected: PASS.
- [ ] **Step 5: Commit** — `docs: API, mimari, tehdit modeli ve öznitelik sözlüğü v1`.

---

### Task 3: URL ayrıştırma + allowlist

**Files:**
- Create: `daemon/app/analyzers/__init__.py`, `daemon/app/analyzers/url_parse.py`, `daemon/app/core/allowlist.py`
- Test: `daemon/tests/test_url_parse.py`, `daemon/tests/test_allowlist.py`

**Interfaces:**
- Consumes: `Vault`, `load_vault` (Task 1).
- Produces:
  - `ParsedUrl(scheme: str, host: str, host_unicode: str, port: int | None, has_userinfo: bool, is_ip: bool, is_local: bool, registrable_domain: str, suffix: str, labels: tuple[str, ...], subdomain_labels: tuple[str, ...])` — `labels` = host'un public suffix hariç tüm etiketleri (ASCII); `is_local` = loopback/özel/link-local IP veya tam `localhost`.
  - `parse_url(raw: str) -> ParsedUrl | None` — yalnızca http/https; geçersizse `None`.
  - `hosting_platform_of(host: str, vault: Vault) -> str | None` — `host == p or host.endswith("." + p)`.
  - `match_allowlist(p: ParsedUrl, vault: Vault) -> str | None` → `"tr_official" | "official_suffix" | "brand_official" | "global" | "tranco" | None`.

Kararlar:
- `tldextract.TLDExtract(suffix_list_urls=(), cache_dir=None, include_psl_private_domains=True)` modül düzeyinde bir kez.
- tldextract suffix bulamazsa (`.localhost` gibi) son etiket suffix sayılır (PSL `*` kuralı; tldts ile parite).
- Tamamen rakam veya `0x` hex host → `IPv4Address(int)`'e çevrilir (WHATWG ile parite); IPv6 köşeli parantezden çıkarılır.
- Host: küçük harf, sondaki nokta atılır; `host_unicode` etiket etiket `idna.decode`, hata olursa ham etiket.
- `match_allowlist` sırası: önce `hosting_platform_of` doluysa veya kayıtlı domain kısaltıcıysa `None`; sonra tr_domains → official_suffixes (`suffix` ya da kayıtlı domainin sonu) → markaların official_domains → global → tranco.

- [ ] **Step 1: Write the failing tests**

```python
@pytest.mark.parametrize("raw", ["HTTPS://PTT-Odeme-TR.XYZ.:443/x", "https://ptt-odeme-tr.xyz/x"])
def test_normalization_equivalence(raw):
    p = parse_url(raw); assert p.host == "ptt-odeme-tr.xyz" and p.registrable_domain == "ptt-odeme-tr.xyz"

def test_parse_basics():
    assert parse_url("javascript:alert(1)") is None and parse_url("chrome://settings") is None
    assert parse_url("http://[::1]:8000/").is_local and parse_url("http://localhost:5173").is_local
    p = parse_url("http://134744072/"); assert p.is_ip and p.host == "8.8.8.8" and not p.is_local
    p = parse_url("https://hgs.ptt.gov.tr.odeme-panel.cfd/")
    assert p.subdomain_labels == ("hgs","ptt","gov","tr") and p.registrable_domain == "odeme-panel.cfd"
    assert parse_url("http://a.b.odeme-panel.localhost:8000/").registrable_domain == "odeme-panel.localhost"
    assert parse_url("https://ptt-borc.github.io/").registrable_domain == "ptt-borc.github.io"
    assert parse_url("https://user@evil.com/").has_userinfo

def test_allowlist(vault):
    assert match_allowlist(parse_url("https://hgsmusteri.ptt.gov.tr/"), vault) in {"tr_official","official_suffix","brand_official"}
    assert match_allowlist(parse_url("https://www.turkiye.gov.tr/"), vault) == "official_suffix"
    assert match_allowlist(parse_url("https://www.garantibbva.com.tr/"), vault) is not None
    assert match_allowlist(parse_url("https://docs.google.com/forms/x"), vault) is None
    assert match_allowlist(parse_url("https://bit.ly/x"), vault) is None
    assert match_allowlist(parse_url("https://ptt-odeme-tr.xyz/"), vault) is None
```

(`vault` fixture'ı `daemon/tests/conftest.py` içinde `load_vault()` döndürür.)

- [ ] **Step 2: Run** `daemon/.venv/Scripts/python -m pytest daemon/tests/test_url_parse.py daemon/tests/test_allowlist.py -q` · Expected: FAIL (import hatası).
- [ ] **Step 3: Implement** `parse_url`, `hosting_platform_of`, `match_allowlist` yukarıdaki kararlarla.
- [ ] **Step 4: Run** aynı komut · Expected: PASS.
- [ ] **Step 5: Commit** — `feat(daemon): URL ayrıştırma ve allowlist`.

---

### Task 4: Lexical sinyaller + skorlama + ortak test örnekleri

**Files:**
- Create: `daemon/app/analyzers/lexical.py`, `daemon/app/scoring.py`, `testdata/url_cases.json`
- Test: `daemon/tests/test_lexical.py`, `daemon/tests/test_url_cases.py`

**Interfaces:**
- Consumes: `ParsedUrl`, `parse_url`, `match_allowlist`, `hosting_platform_of` (Task 3); `Vault` (Task 1).
- Produces:
  - `scoring.WEIGHTS: dict[str, float]` — spec §6.3 ve §6.4 tablolarındaki 20 kod, değerler aynen.
  - `Signal(code: str, detail: str | None, weight: float)` frozen dataclass, `.reason -> str`.
  - `Verdict(verdict: Literal["ALLOW","WARN","BLOCK"], score: float, reasons: tuple[str, ...], host: str, registrable_domain: str, matched_brand: str | None)`.
  - `combine(signals: Sequence[Signal]) -> float`; `decide(score: float) -> str`; `make_verdict(p: ParsedUrl, signals: Sequence[Signal], matched_brand: str | None) -> Verdict`; `allow_verdict(p: ParsedUrl, source: str) -> Verdict` (skor 0, reason `ALLOWLISTED:<source>`).
  - `lexical.fold(s: str, vault) -> str` (Türkçe ASCII katlama + küçük harf); `lexical.homoglyph_candidates(s: str, vault, cap: int = 16) -> list[str]` (çok karakterli girdiler önce, en uzun eşleşme; belirsiz karakterler için kartezyen, en fazla 16 aday, girdinin kendisi hariç).
  - `lexical.url_signals(p: ParsedUrl, vault) -> tuple[list[Signal], str | None]` (sinyaller, matched_brand id).
  - `lexical.analyze_url(raw: str, vault) -> Verdict | None` — parse başarısızsa `None`; allowlist eşleşirse `allow_verdict`.
- Produces (`testdata/url_cases.json`): `{"version":"1","cases":[{"url","expect":"ALLOW|WARN|BLOCK","must_include":[reason prefix...],"needs_tranco":false}]}`

Marka eşleşme algoritması (spec §6.3'ü uygular; TS aynısını yapar):
- Her etiket için `fold` uygulanır; parçalar = etiketin `-` ile bölünmesi; birleşik = tiresiz etiket. LOOKALIKE için `host_unicode` etiketleri kullanılır (Kiril burada görünür).
- `exact_token` eşleşir ⇔ bir parça `== kw` ya da bir parça `== kw+s` / `== s+kw` (`s` ∈ scam_keywords) ya da birleşik etiket `== kw`. `substring` eşleşir ⇔ `kw in birleşik`.
- IMPERSONATION: ham (homoglyph'siz) eşleşme ve `registrable_domain not in brand.official_domains`.
- LOOKALIKE: bir parça/birleşik için `homoglyph_candidates` içinden biri aynı kuralla eşleşiyor (ve ham eşleşme yok).
- FUZZY: `fuzzy=True` anahtarlar, ≥4 karakterli parça/birleşik: `rapidfuzz.distance.Levenshtein.distance ≤ 1` veya `rapidfuzz.distance.JaroWinkler.similarity ≥ 0.92`, ham ve lookalike eşleşme yoksa.
- Tüm markalar içinde en güçlü tek sinyal seçilir (LOOKALIKE > IMPERSONATION > FUZZY, eşitlikte brands.json sırası); `detail` = brand id.
- Diğer sinyaller: `MIXED_SCRIPT` (bir unicode etikette Latin + Kiril/Yunan harf), `IDN_DOMAIN` (`xn--` var, MIXED yok), `AT_SIGN_IN_URL`, `IP_HOST` (`is_ip and not is_local`), `SUSPICIOUS_TLD` (detail `.tld`; suffix'in son etiketi), `EXCESSIVE_SUBDOMAINS` (≥4 alt etiket), `SCAM_KEYWORD` (bir birleşik etikette substring; detail = scam_keywords sırasındaki ilk eşleşen), `HOSTED_ON_SHARED_PLATFORM`, `URL_SHORTENER`, `LONG_HOST` (>50). `is_local` hostlar hiçbir sinyal üretmez.

- [ ] **Step 1: Write the failing tests** — `test_lexical.py` birim testleri ve `url_cases.json` (en az 40 örnek; spec §6.3 "Beklenen örnek kararlar" listesinin hepsi dahil):

```python
def test_combine_and_decide():
    s = [Signal("BRAND_IMPERSONATION","ptt",.55), Signal("SCAM_KEYWORD","odeme",.15), Signal("SUSPICIOUS_TLD",".xyz",.20)]
    assert combine(s) == 0.69 and decide(0.30) == "ALLOW" and decide(0.31) == "WARN" and decide(0.65) == "WARN" and decide(0.66) == "BLOCK"

def test_brand_precedence(vault):
    v = analyze_url("https://ptt-odeme-tr.xyz/", vault)
    assert v.reasons[0] == "BRAND_IMPERSONATION:ptt" and not any(r.startswith("BRAND_LOOKALIKE") for r in v.reasons)
    v = analyze_url("https://g00gle.com/", vault)
    assert v.reasons == ("BRAND_LOOKALIKE:google",) and v.verdict == "BLOCK"
    v = analyze_url("https://" + idna.encode("рtt-borc").decode() + ".com/", vault)   # ilk harf Kiril "р"
    assert v.reasons[0] == "BRAND_LOOKALIKE:ptt" and "MIXED_SCRIPT" in v.reasons and v.verdict == "BLOCK"

def test_no_false_brand_on_generic_words(vault):
    assert analyze_url("https://garantiliurun.com/", vault).verdict == "ALLOW"
    assert analyze_url("https://aptteknik.com/", vault).verdict == "ALLOW"

def test_local_dev_hosts_silent(vault):
    for u in ["http://127.0.0.1:3000/", "http://localhost:5173/", "http://192.168.1.10/"]:
        v = analyze_url(u, vault); assert v.verdict == "ALLOW" and v.reasons == ()

def test_lexical_speed(vault):   # spec §9: ortalama < 2 ms
    urls = [c["url"] for c in CASES] * 25
    t = time.perf_counter(); [analyze_url(u, vault) for u in urls]
    assert (time.perf_counter() - t) / len(urls) < 0.002
```

`test_url_cases.py`: her case için `needs_tranco` yanlışsa `verdict == expect` ve her `must_include` öneki bir reason'ın başında.

- [ ] **Step 2: Run** `daemon/.venv/Scripts/python -m pytest daemon/tests/test_lexical.py daemon/tests/test_url_cases.py -q` · Expected: FAIL.
- [ ] **Step 3: Implement** `scoring.py` ve `lexical.py` yukarıdaki imzalarla. `make_verdict` skoru `round(…, 2)`, reasons'ı Global Constraints sırasıyla üretir.
- [ ] **Step 4: Run** aynı komut · Expected: PASS. Bir örnek beklenenden farklı çıkarsa ağırlığı değil, önce örneğin spec'e uygunluğunu kontrol et; ağırlık değişikliği spec değişikliğidir.
- [ ] **Step 5: Commit** — `feat(daemon): lexical sinyaller, skorlama ve ortak URL örnekleri`.

---

### Task 5: DOM kuralları

**Files:**
- Create: `daemon/app/schemas.py`, `daemon/app/analyzers/dom_rules.py`
- Test: `daemon/tests/test_dom_rules.py`

**Interfaces:**
- Consumes: `analyze_url`/`url_signals`, `match_allowlist`, `make_verdict`, `Signal` (Task 3–4).
- Produces:
  - `schemas.DomSignals` (pydantic, `extra="forbid"`): `has_card_field, has_cvv_field, has_expiry_field, has_tckn_field, has_sms_code_field, has_password_field, form_action_external, is_https: bool`, `brand_hits: list[str]` (en fazla 20 öğe, her biri ≤40 karakter).
  - `schemas.UrlCheckRequest(url: str ≤4096, source: Literal["navigation","redirect","manual"] = "navigation")`, `DomCheckRequest(url: str ≤4096, signals: DomSignals)`, `CheckResponse(verdict, score, reasons: list[str], host, registrable_domain, matched_brand: str | None, rules_version: str, latency_ms: float)` — hepsi `extra="forbid"`.
  - `dom_rules.dom_signals(p: ParsedUrl, s: DomSignals, vault) -> list[Signal]`; `dom_rules.analyze_dom(url: str, s: DomSignals, vault) -> Verdict | None` — allowlist ise `allow_verdict`; değilse URL sinyalleri + DOM sinyalleri tek `make_verdict` ile.

Kurallar (spec §6.4): `sensitive = card|cvv|expiry|tckn|sms|password`; `brand_hits` önce bilinmeyen id'lerden ve kayıtlı domaini o markanın resmi domaini olanlardan arındırılır. `INSECURE_FORM` ⇔ sensitive ve `not is_https`; `CARD_FORM…` ⇔ card|cvv|expiry; `PASSWORD_FORM_WITH_BRAND:<ilk marka>` ⇔ password ve marka var; `TCKN…`; `SMS_CODE…`; `BRAND_CONTENT_MISMATCH:<ilk marka>` ⇔ marka var ve sensitive; `FORM_ACTION_EXTERNAL` ⇔ sensitive ve bayrak.

- [ ] **Step 1: Write the failing tests**

```python
def sig(**kw): return DomSignals(**({k: False for k in BOOLS} | {"is_https": True, "brand_hits": []} | kw))

def test_card_form_on_unknown_shop_warns(vault):
    v = analyze_dom("https://kucukdukkan-ornek.com/odeme", sig(has_card_field=True), vault)
    assert v.verdict == "WARN" and "CARD_FORM_ON_UNTRUSTED_DOMAIN" in v.reasons

def test_brand_password_blocks_on_lookalike_page(vault):
    v = analyze_dom("https://ziraat-giris.xyz/", sig(has_password_field=True, brand_hits=["ziraat"]), vault)
    assert v.verdict == "BLOCK" and any(r.startswith("PASSWORD_FORM_WITH_BRAND") for r in v.reasons)

def test_plain_password_unknown_site_allows(vault):
    assert analyze_dom("https://kucukforum-ornek.com/giris", sig(has_password_field=True), vault).verdict == "ALLOW"

def test_allowlisted_ignores_dom(vault):
    assert analyze_dom("https://www.garantibbva.com.tr/", sig(has_card_field=True, brand_hits=["garanti"]), vault).verdict == "ALLOW"

def test_own_brand_not_mismatch(vault):
    v = analyze_dom("https://hgsmusteri.ptt.gov.tr/", sig(has_card_field=True, brand_hits=["ptt"]), vault)
    assert v.verdict == "ALLOW"

def test_extra_field_rejected():
    with pytest.raises(ValidationError): DomSignals(**(sig().model_dump() | {"card_value": "4111..."}))
```

(Brand id'leri Task 1'deki `brands.json` ile aynı olmalı; testte kullanılan `ziraat`, `garanti`, `ptt` id'leri orada tanımlanır.)

- [ ] **Step 2: Run** `daemon/.venv/Scripts/python -m pytest daemon/tests/test_dom_rules.py -q` · Expected: FAIL.
- [ ] **Step 3: Implement** şemalar ve `analyze_dom`.
- [ ] **Step 4: Run** · Expected: PASS.
- [ ] **Step 5: Commit** — `feat(daemon): DOM sinyal kuralları ve şemalar`.

---

### Task 6: FastAPI uygulaması + erişim korumaları + önbellek

**Files:**
- Create: `daemon/app/core/config.py`, `daemon/app/core/origin_guard.py`, `daemon/app/core/cache.py`, `daemon/app/main.py`, `daemon/app/__main__.py`
- Test: `daemon/tests/test_api.py`, `daemon/tests/test_security.py`

**Interfaces:**
- Consumes: `load_vault`, `analyze_url`, `analyze_dom`, şemalar (Task 1–5).
- Produces:
  - `Settings(host: str = "127.0.0.1", port: int = 8765, allowed_extension_ids: tuple[str, ...] = (), dev_allow_no_origin: bool = False, debug_log_urls: bool = False)`; `Settings.from_env() -> Settings` (`VIGIL_PORT`, `VIGIL_ALLOWED_EXTENSION_IDS` virgüllü, `VIGIL_DEV_ALLOW_NO_ORIGIN`, `VIGIL_DEBUG_LOG_URLS`); `host != "127.0.0.1"` → `ValueError`.
  - `TTLCache(maxsize: int = 5000, ttl_s: float = 600)` `.get(key) -> V | None`, `.set(key, value)`.
  - `create_app(settings: Settings | None = None, vault: Vault | None = None) -> FastAPI`.
  - `python -m app` (cwd `daemon/`) → `uvicorn.run(create_app(), host=s.host, port=s.port, access_log=False)`.

Davranış (spec §6.1–6.2):
- Saf ASGI middleware sırası: Host kontrolü (`127.0.0.1:<port>` veya `localhost:<port>`, değilse 403) → gövde sınırı (`content-length > 16384` → 413) → `/v1/*` için Origin kontrolü (`^chrome-extension://[a-p]{32}$`; ID listesi doluysa listede olmalı; yoksa 403, dev bayrağı hariç).
- CORS: yalnızca izinli origin'i yansıtır, `POST, GET, OPTIONS`, `Content-Type`.
- `/v1/check/url` önbelleği `url` anahtarıyla; `/v1/check/dom` önbelleksiz. `analyze_*` `None` dönerse 422.
- `latency_ms` istek başına ölçülür; log satırı yalnızca `verdict` ve `latency_ms` (URL yalnızca debug bayrağıyla).

- [ ] **Step 1: Write the failing tests**

```python
EXT = "chrome-extension://" + "a"*32
H = {"host": "127.0.0.1:8765", "origin": EXT}

def test_health(client): r = client.get("/health", headers={"host":"127.0.0.1:8765"}); assert r.json()["mode"] == "heuristic"
def test_check_url_block(client):
    r = client.post("/v1/check/url", json={"url":"https://ptt-odeme-tr.xyz/"}, headers=H)
    assert r.status_code == 200 and r.json()["verdict"] == "BLOCK" and len(r.json()["rules_version"]) == 12
def test_wrong_host_403(client): assert client.get("/health", headers={"host":"evil.com"}).status_code == 403
def test_web_origin_403(client):
    assert client.post("/v1/check/url", json={"url":"https://a.com"}, headers={**H, "origin":"https://evil.com"}).status_code == 403
def test_missing_origin_403(client): assert client.post("/v1/check/url", json={"url":"https://a.com"}, headers={"host":"127.0.0.1:8765"}).status_code == 403
def test_rejects_oversize_and_extra_fields(client):
    assert client.post("/v1/check/url", json={"url":"https://a.com/"+"x"*5000}, headers=H).status_code == 422
    assert client.post("/v1/check/url", content=b"{" + b" "*20000 + b"}", headers={**H,"content-type":"application/json"}).status_code == 413
    assert client.post("/v1/check/url", json={"url":"javascript:alert(1)"}, headers=H).status_code == 422
    assert client.post("/v1/check/dom", json={"url":"https://a.com","signals":{"card_value":"4111"}}, headers=H).status_code == 422
def test_non_loopback_host_refused(): pytest.raises(ValueError, Settings, host="0.0.0.0")
def test_zero_egress(monkeypatch, vault):   # analiz ve uygulama kurulumu loopback dışına soket açmaz
    real = socket.socket.connect
    def guard(self, addr):
        if addr[0] not in ("127.0.0.1", "::1", "localhost"): raise AssertionError(f"dış bağlantı: {addr}")
        return real(self, addr)
    monkeypatch.setattr(socket.socket, "connect", guard)
    app = create_app(vault=load_vault()); c = TestClient(app)
    for case in CASES: c.post("/v1/check/url", json={"url": case["url"]}, headers=H)
def test_urls_not_logged(client, caplog):
    client.post("/v1/check/url", json={"url":"https://gizli-ornek-adres.xyz/"}, headers=H)
    assert "gizli-ornek-adres" not in caplog.text
```

- [ ] **Step 2: Run** `daemon/.venv/Scripts/python -m pytest daemon/tests -q` · Expected: yeni testler FAIL, öncekiler PASS.
- [ ] **Step 3: Implement** config, guard, cache, `create_app`, `__main__`.
- [ ] **Step 4: Run** tüm daemon testleri · Expected: hepsi PASS. Ek duman testi: `cd daemon; .venv/Scripts/python -m app` çalışırken `curl -s -H "Host: 127.0.0.1:8765" http://127.0.0.1:8765/health` → `"status":"ok"`; sonra süreci durdur.
- [ ] **Step 5: Commit** — `feat(daemon): FastAPI uçları, host/origin koruması ve önbellek`.

---

### Task 7: Eklenti iskeleti + çevrimdışı kurallar (TS paritesi)

**Files:**
- Create: `extension/package.json`, `tsconfig.json`, `vite.config.ts`, `vite.content.config.ts`, `vitest.config.ts`, `manifest.json`, `scripts/gen_tranco.mjs`
- Create: `extension/src/lib/types.ts`, `vault.ts`, `url_parse.ts`, `similarity.ts`, `luhn.ts`, `tckn.ts`, `extension/src/offline_rules.ts`
- Test: `extension/tests/similarity.test.ts`, `luhn_tckn.test.ts`, `offline_parity.test.ts`

**Interfaces:**
- Consumes: `brand-vault/*.json` ve `testdata/url_cases.json` (Vite JSON import ile, Task 1 ve 4 biçimleri).
- Produces (TS, Python'un aynası):
  - `types.ts`: `type VerdictKind = "ALLOW"|"WARN"|"BLOCK"`; `interface Verdict { verdict; score: number; reasons: string[]; host: string; registrable_domain: string; matched_brand: string|null; source: "daemon"|"offline" }`; `interface DomSignals` (Task 5 alanlarıyla birebir); `type FieldKind = "CARD"|"CVV"|"EXPIRY"|"TCKN"|"SMS_CODE"|"PASSWORD"`.
  - `vault.ts`: `export const VAULT` (Task 1 alanlarının camelCase karşılığı; `tranco` = `src/generated/tranco10k.json`).
  - `url_parse.ts`: `parseUrl(raw: string): ParsedUrl | null` — `new URL` + `tldts.parse(host, { allowPrivateDomains: true })`; `hostUnicode` `punycode.toUnicode`.
  - `similarity.ts`: `levenshtein(a, b): number`, `jaroWinkler(a, b): number` (prefix ölçeği 0.1, en fazla 4 karakter önek; rapidfuzz varsayılanıyla aynı sonuç).
  - `luhn.ts`: `isLuhnValid(digits: string): boolean`, `looksLikeCard(value: string): boolean` (boşluk/tire atılır, 13–19 hane, Luhn).
  - `tckn.ts`: `isValidTckn(value: string): boolean` (11 hane, ilk hane ≠ 0, 10. hane = ((tek konumlar toplamı×7 − çift konumlar toplamı) mod 10), 11. hane = ilk 10 toplamı mod 10).
  - `offline_rules.ts`: `checkUrlOffline(url: string): Verdict | null`, `matchAllowlist(p: ParsedUrl): string | null`, `isTrustedHost(url: string): boolean` — Task 3–4 algoritmasının birebir karşılığı.
- `gen_tranco.mjs`: `brand-vault/tranco/tranco_top100k.txt` varsa ilk 10.000 satırı, yoksa `[]` olarak `src/generated/tranco10k.json`'a yazar; `prebuild` ve `pretest` script'i.
- Build: `vite build` (background ES modül, popup ve blocked HTML girişleri) + `vite build -c vite.content.config.ts` (content, lib modu, `iife`, tek dosya `dist/content.js`); `manifest.json` `dist/`'e kopyalanır. Manifest: MV3, `permissions: ["webNavigation","storage","tabs","alarms"]`, `host_permissions: ["http://127.0.0.1:8765/*"]`, `background.service_worker: "background.js"` + `type: "module"`, content script `matches: ["http://*/*","https://*/*"]`, `all_frames: true`, `run_at: "document_start"`, `action.default_popup: "popup.html"`.

- [ ] **Step 1: Write the failing tests**

```ts
test("jaroWinkler/levenshtein pinned values", () => {
  expect(levenshtein("goggle", "google")).toBe(1);
  expect(jaroWinkler("martha", "marhta")).toBeCloseTo(0.9611, 4);
  expect(jaroWinkler("dixon", "dicksonx")).toBeCloseTo(0.8133, 4);
});
test("luhn & tckn", () => {
  expect(looksLikeCard("4111 1111 1111 1111")).toBe(true);
  expect(looksLikeCard("4111 1111 1111 1112")).toBe(false);
  expect(isValidTckn("10000000146")).toBe(true);
  expect(isValidTckn("10000000147")).toBe(false);
  expect(isValidTckn("01234567890")).toBe(false);
});
test.each(CASES.filter(c => !c.needs_tranco))("parity %s", (c) => {
  const v = checkUrlOffline(c.url)!;
  expect(v.verdict).toBe(c.expect);
  for (const p of c.must_include) expect(v.reasons.some(r => r.startsWith(p))).toBe(true);
});
```

- [ ] **Step 2: Run** `cd extension; npm install; npm test` · Expected: FAIL. (Bağımlılıklar: `tldts`, `punycode`; dev: `typescript`, `vite`, `vitest`, `jsdom`, `@types/chrome`.)
- [ ] **Step 3: Implement** lib dosyaları ve `offline_rules.ts`. Aynı Python test değerleri için `daemon/tests/test_lexical.py`'ye `jaro_winkler("martha","marhta") ≈ 0.9611` sabitleme testi eklenir (rapidfuzz ile TS'nin aynı sayıyı verdiği garanti olsun).
- [ ] **Step 4: Run** `npm test` ve `npm run build` · Expected: testler PASS; `extension/dist/` içinde `manifest.json, background.js, content.js, popup.html, blocked.html`.
- [ ] **Step 5: Commit** — `feat(extension): MV3 iskeleti ve çevrimdışı kural paritesi`.

---

### Task 8: Form kalkanı (content script)

**Files:**
- Create: `extension/src/shield/field_classifier.ts`, `extension/src/shield/policy.ts`, `extension/src/ui/block_overlay.ts`, `extension/src/ui/reasons.ts`, `extension/src/content.ts`
- Test: `extension/tests/field_classifier.test.ts`, `policy.test.ts`, `content_shield.test.ts`

**Interfaces:**
- Consumes: `looksLikeCard`, `isValidTckn`, `VAULT`, `FieldKind`, `DomSignals` (Task 7).
- Produces:
  - `classifyField(el: HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement): FieldKind | null` — spec §7.3 sırası: `autocomplete` → `type=password` → ad/id/placeholder/aria-label/`<label>` metni (`fold` sonrası Türkçe+İngilizce desenler).
  - `classifyValue(value: string): "CARD" | "TCKN" | null`.
  - `findBrandHits(doc: Document): string[]` — title, h1–h3, `img[alt]`, `img[title]`; en fazla 300 öğe ve 50.000 karakter; `exact_token` anahtarı kelime sınırıyla, `substring` anahtarı içerikte; brand id'leri döner.
  - `collectSignals(doc: Document, pageHost: string): DomSignals` — `form_action_external`: hassas alan içeren formun `action` kayıtlı domaini sayfanınkinden farklı.
  - `policy.shouldShield(kind: FieldKind, ctx: { trusted: boolean; passed: boolean; brandMismatch: boolean; urlScore: number }): boolean` — trusted/passed → false; PASSWORD → `brandMismatch || urlScore >= 0.31`; diğer türler → true.
  - `reasons.renderReasons(reasons: string[], host: string): string[]` — en fazla 3 satır, `reason_texts_tr.json` şablonları; marka adı brands.json `name`.
  - `showShieldOverlay(opts: { host: string; lines: string[]; onLeave(): void; onProceed(alwaysTrust: boolean): void }): void` — Shadow DOM, opak, `z-index: 2147483647`, başlık "DUR!", birincil "Bu sayfadan çık", ikincil "Riski anlıyorum, yine de devam et" (onay kutusu + 5 sn geri sayım sonra aktif), "Bu siteye her zaman güven" kutusu.
- Mesajlar (content → background, `chrome.runtime.sendMessage`): `{type:"GET_TAB_STATE"}` → `{trusted: boolean, passed: boolean, urlScore: number, verdict: VerdictKind | null, reasons: string[]}`; `{type:"DOM_SIGNALS", url, signals}`; `{type:"GRANT_PASS", alwaysTrust: boolean}` (background gönderenin sekme+domainini kullanır).

`content.ts` davranışı: çerçevenin kendi host'u `isTrustedHost` ise hiçbir şey yapmaz. `focusin` (capture) → `classifyField` → `shouldShield` ise alanı `blur` et + overlay. `input` (capture) → `classifyValue` → kalkan koşulunda alanı temizle + overlay (değer değişkende tutulmaz). `submit` (capture) → form hassas alan içeriyor ve (`shouldShield` veya WARN kilidi) ise `preventDefault` + overlay. Yalnızca üst çerçeve `DOM_SIGNALS` gönderir: `DOMContentLoaded`'da ve `MutationObserver` ile 500 ms debounce. WARN ise sarı şerit (Task 10) gösterilir.

- [ ] **Step 1: Write the failing tests** (jsdom)

```ts
test("classifies by autocomplete, type and Turkish labels", () => {
  expect(classifyField(input({ autocomplete: "cc-number" }))).toBe("CARD");
  expect(classifyField(input({ type: "password" }))).toBe("PASSWORD");
  expect(classifyField(labeled("T.C. Kimlik No"))).toBe("TCKN");
  expect(classifyField(labeled("Son Kullanma Tarihi"))).toBe("EXPIRY");
  expect(classifyField(input({ placeholder: "SMS doğrulama kodu" }))).toBe("SMS_CODE");
  expect(classifyField(input({ name: "cvv2" }))).toBe("CVV");
  expect(classifyField(input({ name: "kullanici_adi" }))).toBeNull();
});
test("approved password policy", () => {
  const base = { trusted: false, passed: false, brandMismatch: false, urlScore: 0 };
  expect(shouldShield("PASSWORD", base)).toBe(false);
  expect(shouldShield("PASSWORD", { ...base, brandMismatch: true })).toBe(true);
  expect(shouldShield("PASSWORD", { ...base, urlScore: 0.31 })).toBe(true);
  expect(shouldShield("CARD", base)).toBe(true);
  expect(shouldShield("CARD", { ...base, passed: true })).toBe(false);
});
test("observes late-added card field and shields on focus", async () => { /* alanı 600 ms sonra ekle, focus et, shadow root'ta "DUR!" bekle */ });
test("typed card value is cleared and never sent", async () => { /* input'a "4111111111111111" yaz; alan boş; sendMessage çağrılarının hiçbirinde "4111" yok */ });
```

- [ ] **Step 2: Run** `cd extension; npm test` · Expected: yeni testler FAIL.
- [ ] **Step 3: Implement** yukarıdaki dosyalar.
- [ ] **Step 4: Run** `npm test` · Expected: PASS.
- [ ] **Step 5: Commit** — `feat(extension): canlı form kalkanı`.

---

### Task 9: Arka plan: gezinme kontrolü, daemon istemcisi, durum

**Files:**
- Create: `extension/src/lib/daemon_client.ts`, `extension/src/lib/state.ts`, `extension/src/background.ts`
- Test: `extension/tests/daemon_client.test.ts`, `state.test.ts`, `background_flow.test.ts`

**Interfaces:**
- Consumes: `checkUrlOffline`, `parseUrl`, `Verdict`, `DomSignals` (Task 7); mesaj biçimleri (Task 8).
- Produces:
  - `daemon_client`: `checkUrl(url: string, source: "navigation"|"redirect"|"manual", timeoutMs = 300): Promise<Verdict | null>`, `checkDom(url: string, signals: DomSignals, timeoutMs = 300): Promise<Verdict | null>`, `health(timeoutMs = 500): Promise<boolean>` — `AbortController`; hata/zaman aşımı → `null`/`false`; daemon kapalı işaretliyse (`isDaemonUp() === false`) ağa hiç çıkmadan `null`.
  - `state` (`chrome.storage.session` / `.local`): `isDaemonUp()/setDaemonUp(b)`; `cacheGet(url)/cacheSet(url, v)` (10 dk); `hasPass(tabId, domain)/grantPass(tabId, domain)` (30 dk, sekme kapanınca `chrome.tabs.onRemoved` ile silinir); `isException(domain)/addException(domain)/removeException(domain)/listExceptions()` (`storage.local`, yalnızca kayıtlı domain); `putBlockRecord(rec: { url: string; host: string; reasons: string[]; score: number; tabId: number }): Promise<string>` (rastgele id) / `getBlockRecord(id)`; `setTabState(tabId, s)/getTabState(tabId)`.
  - `background.ts`: `handleNavigation(tabId: number, url: string, source): Promise<void>` ve spec §7.1 akışı.

Akış kararları:
- `webNavigation.onBeforeNavigate` (frameId 0) → `handleNavigation(..., "navigation")`; `onCommitted` (frameId 0) → host son kontrol edilenden farklıysa `"redirect"`. http/https dışı ve `chrome.runtime.getURL("")` ile başlayanlar atlanır.
- Sıra: istisna → geçiş izni → önbellek → daemon → çevrimdışı. Sonuç `setTabState` ile saklanır; rozet: WARN sarı "!", BLOCK kırmızı "✕", ALLOW boş.
- BLOCK → `putBlockRecord` → `chrome.tabs.update(tabId, { url: chrome.runtime.getURL("blocked.html?id=" + id) })`. `DOM_SIGNALS` (yalnızca frameId 0, sekme trusted/passed değilse) → `checkDom`; BLOCK ise aynı yol; daemon yoksa hiçbir şey yapılmaz (spec §7.1).
- `GRANT_PASS` → `grantPass(sender.tab.id, registrable)`; `alwaysTrust` ise `addException`. Engel sayfası da aynı mesajı `tabId` ve `domain` alanlarıyla gönderir.
- Sağlık: `onStartup`/`onInstalled` ve `chrome.alarms` (`health`, 1 dk) → `setDaemonUp`; kapalıysa genel rozet "OFF" gri + başlık "Yerel Motor Kapalı", açılınca temizlenir.

- [ ] **Step 1: Write the failing tests** (`chrome` API'leri için küçük bir bellek içi sahte nesne `tests/chrome_fake.ts`; `fetch` sahte)

```ts
test("daemon timeout falls back within 300ms", async () => { /* fetch hiç dönmüyor → checkUrl 350 ms içinde null */ });
test("daemonUp=false skips network", async () => { /* setDaemonUp(false) → checkUrl fetch'i çağırmaz */ });
test("BLOCK redirects to blocked.html without URL in query", async () => {
  /* daemon BLOCK → tabs.update url'si /blocked\.html\?id=[A-Za-z0-9-]+$/ ; orijinal URL query'de yok */ });
test("offline fallback blocks known-bad when daemon down", async () => { /* ptt-odeme-tr.xyz → BLOCK, source "offline" */ });
test("pass scope: same domain no loop, other domain checked", async () => {
  /* grantPass(1,"ptt-odeme-tr.xyz") → aynı domain redirect'te tabs.update yok; başka kötü domainde var */ });
test("non-http and extension pages ignored", async () => { /* chrome://, file://, chrome-extension:// → fetch ve tabs.update yok */ });
test("exceptions store domain only", async () => { /* addException("a.com") → storage.local'de yalnızca "a.com" */ });
```

- [ ] **Step 2: Run** `npm test` · Expected: yeni testler FAIL.
- [ ] **Step 3: Implement** `daemon_client.ts`, `state.ts`, `background.ts`.
- [ ] **Step 4: Run** `npm test` ve `npm run build` · Expected: PASS, build hatasız.
- [ ] **Step 5: Commit** — `feat(extension): gezinme kontrolü, daemon istemcisi ve durum yönetimi`.

---

### Task 10: Arayüz: engel sayfası, sarı şerit, popup

**Files:**
- Create: `extension/src/pages/blocked.html`, `extension/src/pages/blocked.ts`, `extension/src/ui/warn_banner.ts`, `extension/src/popup/popup.html`, `extension/src/popup/popup.ts`
- Modify: `extension/src/content.ts` (WARN'da `showWarnBanner`)
- Test: `extension/tests/ui.test.ts`

**Interfaces:**
- Consumes: `getBlockRecord`, `renderReasons`, `listExceptions/removeException`, `GRANT_PASS` mesajı, `getTabState`, `health` (Task 8–9).
- Produces: `showWarnBanner(lines: string[]): void` (Shadow DOM, sayfanın üstünde sabit, kapatılabilir, "Bu sayfada hassas bilgi gönderimi kilitlendi" notu).

Engel sayfası: `?id=` ile kaydı okur; başlık "DUR!", `renderReasons` satırları, adres (host) kalın. "Bu sayfadan çık" → `history.length > 2` ise `history.go(-2)` değilse `chrome.tabs.update({ url: "chrome://newtab/" })`. "Riski anlıyorum, yine de devam et" → onay kutusu + 5 sn geri sayım; tıklanınca `GRANT_PASS` (`tabId`, `domain`, `alwaysTrust`) sonra `location.replace(rec.url)`. Kayıt bulunamazsa genel bir uyarı ve yalnızca "çık" butonu. Popup: daemon durumu ("Yerel motor çalışıyor" / "Yerel Motor Kapalı — temel koruma açık"), açık sekmenin kararı ve en fazla 3 gerekçe satırı, istisna listesi ve "Kaldır" butonları.

- [ ] **Step 1: Write the failing tests** (jsdom)

```ts
test("blocked page renders Turkish reasons and gated proceed", async () => {
  /* kayıt: host "hgs-borc-sorgu.xyz", reasons ["BRAND_IMPERSONATION:hgs","SUSPICIOUS_TLD:.xyz"]
     → sayfada "DUR!" ve "hgs-borc-sorgu.xyz"; devam butonu disabled; kutu işaretli + 5 sn (fake timers) sonra enabled */ });
test("missing record shows only leave button", async () => { /* ... */ });
test("warn banner is isolated in shadow DOM", () => { /* showWarnBanner → document.body'de tek host öğe, shadowRoot içinde metin */ });
test("popup lists and removes exceptions", async () => { /* ... */ });
```

- [ ] **Step 2: Run** `npm test` · Expected: yeni testler FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `npm test` ve `npm run build` · Expected: PASS.
- [ ] **Step 5: Commit** — `feat(extension): engel sayfası, sarı uyarı şeridi ve popup`.

---

### Task 11: Uçtan uca deneme sayfaları + Tranco aracı + çalıştırma rehberi

**Files:**
- Create: `testdata/pages/fake_hgs.html`, `fake_bank_login.html`, `plain_forum_login.html`, `card_shop.html`, `late_card_field.html`
- Create: `tools/fetch_tranco.py`, `daemon/tests/test_fetch_tranco.py`
- Modify: `README.md` (kurulum, çalıştırma, eklentiyi yükleme, E2E kontrol listesi)

**Interfaces:**
- Produces: `fetch_tranco.extract_top(csv_text: str, n: int = 100_000) -> list[str]` (CSV `rank,domain`; küçük harf, boş/yinelenen atılır); `main()` indirir, `brand-vault/tranco/tranco_top100k.txt` yazar. `main()` yalnızca kullanıcı açıkça çalıştırınca ağa çıkar; testler ağsızdır.

- [ ] **Step 1: Write the failing test** — `extract_top("1,google.com\n2,Example.COM\n3,google.com\n", 10) == ["google.com", "example.com"]`.
- [ ] **Step 2: Run** `daemon/.venv/Scripts/python -m pytest daemon/tests/test_fetch_tranco.py -q` · Expected: FAIL.
- [ ] **Step 3: Implement** aracı ve sayfaları. Sayfalar: `fake_hgs.html` (başlık "HGS Borç Ödeme - PTT", kart/SKT/CVV alanları); `fake_bank_login.html` ("Ziraat Bankası İnternet Şubesi", TCKN + şifre); `plain_forum_login.html` (markasız şifre); `card_shop.html` (markasız kendi kart formu); `late_card_field.html` (kart alanı 2 sn sonra eklenir). README E2E listesi, sunucu `py -3.11 -m http.server 8000 --bind 127.0.0.1 --directory testdata/pages` ile:
  1. `http://hgs.ptt.gov.tr.odeme-panel.localhost:8000/fake_hgs.html` → engel sayfası.
  2. `http://ziraat-giris.localhost:8000/fake_bank_login.html` → WARN şeridi; TCKN veya şifre alanında kırmızı kalkan.
  3. `http://kucukforum.localhost:8000/plain_forum_login.html` → şifre alanında sessiz.
  4. `http://kucukdukkan.localhost:8000/card_shop.html` → kart alanında kırmızı kalkan; "devam et" sonrası 30 dk sessiz.
  5. `http://kucukdukkan.localhost:8000/late_card_field.html` → sonradan gelen alanda kalkan.
  6. Daemon kapatılınca 1 dk içinde rozet "OFF", 1. adım çevrimdışı kuralla yine engellenir.
- [ ] **Step 4: Run** tüm testler: `daemon/.venv/Scripts/python -m pytest daemon/tests -q` ve `cd extension; npm test; npm run build` · Expected: hepsi PASS. Ardından daemon'u başlatıp `curl` ile `/v1/check/url` (Origin başlıklı) üzerinden E2E listesindeki 1–4. URL'lerin kararlarını doğrula. Tarayıcıda E2E listesini Ahmet çalıştırır (paketlenmemiş eklenti yükleme elle yapılır); doğrulanamayan adımlar raporda açıkça belirtilir.
- [ ] **Step 5: Commit** — `feat: E2E deneme sayfaları, Tranco aracı ve çalıştırma rehberi`.

**Not:** `tools/fetch_tranco.py`'nin gerçek indirmesi (tranco-list.eu'dan) bu görev içinde **çalıştırılmaz**; Ahmet'e sorulur.
