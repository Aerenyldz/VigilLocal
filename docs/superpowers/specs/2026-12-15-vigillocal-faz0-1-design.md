# VigilLocal — Faz 0 + Faz 1 Tasarım Dokümanı

Tarih: 2026-12-15 · Durum: Onaylandı (Ahmet), uygulama planı bekleniyor
Üst referans: kullanıcının "VigilLocal Proje Bağlamı ve Teknik Araştırma Dokümanı" (bu dokümanda "ana doküman").

## 1. Amaç ve neden

VigilLocal, Türkiye'deki yaygın dolandırıcılık bağlantılarını (sahte HGS/PTT borç ödeme, kargo ücreti,
e-Devlet, banka girişi, sahte e-ticaret) kullanıcı kart, şifre, T.C. kimlik veya SMS kodu girmeden **önce**
yakalayan, %100 yerel çalışan bir PC güvenlik sistemidir. Hiçbir URL, DOM veya kullanıcı girdisi dışarı çıkmaz.

Faz 0 + Faz 1'in hedefi: **günlük kullanımda gerçek koruma sağlayan ilk çalışan MVP.**
- Faz 0: iskelet, veri dosyaları, API sözleşmesi, öznitelik sözlüğü.
- Faz 1: Katman 1 (URL/domain kural motoru) + Katman 4 (canlı form/kart kalkanı) + kırmızı/sarı uyarı arayüzü,
  Chrome/Edge MV3 eklentisi, birim testleri.

## 2. Hedefler, hedef olmayanlar, anti-hedefler

**Hedefler**
- Yerel motor (daemon): FastAPI, yalnızca `127.0.0.1:8765`, uçlar `/health`, `/v1/check/url`, `/v1/check/dom`.
- URL kural motoru: allowlist, marka taklidi, harf hilesi (homoglyph/punycode), yapısal sinyaller → 0–1 skor + `reasons[]`.
- Eklenti: gezinme kontrolü, engelleme sayfası, sarı uyarı şeridi, canlı form kalkanı, motor kapalıyken çevrimdışı kurallar.
- Python ve TypeScript tarafının aynı test örneklerinden aynı kararı vermesi.

**Hedef olmayanlar (bu fazlarda yapılmayacak)**
- Playwright sandbox, yönlendirme çözme (Faz 2), ONNX/ML ve görsel marka analizi (Faz 3), win-router (Faz 4).
- SQLite (Faz 1'de önbellek bellekte tutulur), otomatik başlatma / kurulum paketi, Firefox, mağaza yayını.
- Türkçe dışında arayüz dili.
- Sonraki fazların klasörleri/boş modülleri oluşturulmaz; fazı gelince açılır.

**Anti-hedefler (teknik olarak çalışsa bile başarısızlık sayılır)**
- Çalışma anında herhangi bir dış ağ bağlantısı (kütüphanelerin gizli indirmeleri dahil).
- Kullanıcının yazdığı kart/CVV/TCKN/şifre/SMS kodunun saklanması, loglanması veya daemon'a gönderilmesi.
- Daemon kapalıyken interneti kilitlemek.
- Alarm yorgunluğu: sıradan sitelerde (forumlar, küçük siteler, yerel geliştirme sunucuları) uyarı yağdırmak.
- Ziyaret edilen URL'lerin varsayılan olarak diske/loga yazılması.

## 3. Kısıtlar

- Python 3.11+ (makinede 3.11.9), Node 24, Windows 11. Chrome ve Edge MV3.
- Ana dokümandaki kırmızı çizgiler (bölüm 8) aynen geçerlidir. Özetle:
  1. Daemon yalnızca 127.0.0.1'de dinler; hiçbir URL, ekran görüntüsü, DOM veya kullanıcı girdisi dışarı gönderilmez.
  2. Form kalkanı yazılan kart/CVV/şifre değerini bellekte tutmaz, loglamaz, daemon'a göndermez; yalnızca tarayıcı içinde
     anlık desen kontrolü yapıp boolean sonuç kullanır.
  3. (Faz 2 sandbox kuralları: indirme yok, geçici profil, yerel ağ IP'lerine erişim yok, ≤3000 ms — bu fazda kapsam dışı.)
  4. Fail-safe: daemon kapalıysa eklenti interneti kilitlemez; kendi çevrimdışı kuralları + form kalkanıyla çalışır ve
     ikonda "Yerel Motor Kapalı" gösterir.
  5. FEATURE_DICTIONARY.v1.json değişirse ONNX modeli yeniden eğitilmeden prodüksiyon kararı veremez (kural tabanlı gölge moda düşer).
     Faz 1'de model olmadığı için mod her zaman `heuristic`'tir.
- Karar eşikleri (ana doküman bölüm 4): skor iki ondalığa yuvarlanır; `< 0.31` ALLOW, `0.31–0.65` WARN, `≥ 0.66` BLOCK.
- MV3, sayfa yüklenmesini bekletemez (`webRequestBlocking` yok). Engelleme, gezinme başlar başlamaz sekmeyi
  uyarı sayfasına çevirerek yapılır; sahte sayfa çok kısa süre görünebilir. Bu sınır THREAT_MODEL.md'de yazılır.

## 4. Yaklaşımlar

Ana sorun: eklenti, daemon kapalıyken de çalışmak zorunda (fail-safe), yani URL kuralları iki yerde lazım.

| Yaklaşım | Artı | Eksi |
|---|---|---|
| **A. Ortak veri + iki dilde mantık + ortak test örnekleri** (seçilen) | Basit, iki taraf bağımsız çalışır; veri tek kaynaktan gelir; kayma testlerle yakalanır | Mantık kodu iki kez yazılır |
| B. Mantık yalnızca daemon'da, eklenti ince | Tek kod | Daemon kapalıyken koruma yok — ana dokümandaki fail-safe kuralını çiğner |
| C. Kuralları Rust/WASM ile tek kaynaktan derlemek | Gerçek tek kod | MVP için aşırı karmaşık; ana doküman Rust'ı ileri faza bırakıyor |

Seçim: **A**. Marka, domain, TLD, homoglyph ve gerekçe metinleri `brand-vault/` altında JSON; her iki taraf
bunları okur. `testdata/url_cases.json` hem pytest hem vitest tarafından koşulur.

## 5. Klasör yapısı

```
VigilLocal/
├── brand-vault/                 # Ortak veri (tek kaynak); her dosyada "version" alanı
│   ├── tr_allowlist.json        # Resmi TR kurum/banka/kargo/ödeme domainleri + resmi ikinci düzeyler (gov.tr…)
│   ├── global_allowlist.json    # Elle seçilmiş ~200 küresel büyük domain (Tranco yokken taban)
│   ├── brands.json              # 50+ marka: id, görünen ad, resmi domainler, anahtar kelimeler + eşleşme modu
│   ├── homoglyphs.json          # Harf hilesi normalize tablosu (0→o, 1→l, Kiril→Latin, Türkçe→ASCII…)
│   ├── risky_tlds.json · shorteners.json · hosting_platforms.json · scam_keywords.json
│   ├── reason_texts_tr.json     # Gerekçe kodu → sade Türkçe metin şablonu
│   └── tranco/                  # tranco_top100k.txt — kurulumda tek seferlik indirilir (gitignore)
├── testdata/
│   ├── url_cases.json           # Ortak URL örnekleri + beklenen karar (ve gerekli reason kodları)
│   └── pages/                   # Uçtan uca deneme için sahte HGS/PTT/banka sayfaları (yerelde servis edilir)
├── daemon/
│   ├── pyproject.toml           # fastapi, uvicorn, pydantic v2, tldextract, rapidfuzz, idna; dev: pytest, httpx
│   ├── app/
│   │   ├── __main__.py          # python -m app → uvicorn 127.0.0.1:8765
│   │   ├── main.py              # FastAPI uygulaması ve uçlar
│   │   ├── schemas.py
│   │   ├── core/config.py · core/allowlist.py · core/origin_guard.py · core/vault.py (JSON yükleyici)
│   │   ├── analyzers/lexical.py · analyzers/dom_rules.py
│   │   └── scoring.py
│   └── tests/
├── extension/
│   ├── manifest.json · package.json · vite.config.ts · tsconfig.json
│   ├── src/background.ts · src/offline_rules.ts · src/lib/ (luhn, tckn, similarity, url_parse)
│   ├── src/content.ts · src/shield/field_classifier.ts · src/ui/block_overlay.ts · src/ui/warn_banner.ts
│   ├── src/pages/blocked.html/.ts · src/popup/popup.html/.ts
│   └── tests/
├── tools/fetch_tranco.py        # Tek seferlik indirme (kullanıcı onayıyla çalıştırılır)
└── docs/ARCHITECTURE.md · API.md · FEATURE_DICTIONARY.v1.json · THREAT_MODEL.md
```

## 6. Daemon

### 6.1 Ağ ve erişim güvenliği
- `config.py` host'u `127.0.0.1` dışında bir değere ayarlamayı reddeder (başlangıçta hata verir).
- **Host kontrolü:** `Host` başlığı yalnızca `127.0.0.1:8765` veya `localhost:8765` olabilir (DNS rebinding önlemi). Tüm uçlar.
- **Origin kontrolü:** `/v1/*` uçları yalnızca `Origin: chrome-extension://…` (Edge de bu şemayı kullanır) kabul eder.
  Config'te isteğe bağlı sabit eklenti ID listesi; boşsa her `chrome-extension://` kabul edilir.
  Origin'siz istekler 403; geliştirme için `VIGIL_DEV_ALLOW_NO_ORIGIN=1` bayrağı. `/health` Origin istemez.
- CORS yanıtı yalnızca izinli origin'e döner. Gövde sınırı 16 KB, URL en fazla 4096 karakter.
- Varsayılan log: URL yok, yalnızca karar ve süre. `VIGIL_DEBUG_LOG_URLS=1` ile açılır.
- Çalışma anında sıfır dış bağlantı: `tldextract` paket içi PSL kopyasıyla çalıştırılır
  (`suffix_list_urls=()`, `cache_dir=None`/kapalı). Bir test, analiz sırasında loopback dışı soket açılmadığını kanıtlar.

### 6.2 API (ayrıntı docs/API.md'de)
- `GET /health` → `{status:"ok", version, rules_version, mode:"heuristic", tranco_loaded:bool}`
- `POST /v1/check/url` ← `{url, source?: "navigation"|"redirect"|"manual"}`
- `POST /v1/check/dom` ← `{url, signals:{has_card_field, has_cvv_field, has_expiry_field, has_tckn_field,
  has_sms_code_field, has_password_field, form_action_external, is_https, brand_hits:[brand_id]}}`
  — yalnızca evet/hayır ve marka id'leri; **hiçbir alan değeri yok**. Şemada fazladan alan reddedilir.
- Ortak yanıt: `{verdict:"ALLOW"|"WARN"|"BLOCK", score, reasons:["CODE:detay"], host, registrable_domain,
  matched_brand?, rules_version, latency_ms}`
- Önbellek: bellekte LRU (ör. 5000 kayıt, 10 dk). Diske yazılmaz.

### 6.3 URL analizi (lexical.py) — algoritma
1. Yalnızca `http/https` analiz edilir; diğer şemalar ALLOW (analiz dışı).
2. Host küçük harfe, sondaki nokta ve port atılır. Userinfo (`@`) varsa `AT_SIGN_IN_URL`.
3. IP host (IPv4, IPv6, ondalık/hex tamsayı biçimleri) → `IP_HOST`. **İstisna:** loopback/özel IP ve tam
   `localhost` sinyal üretmez (yerel geliştirme sunucuları uyarı almaz).
4. Kayıtlı domain PSL ile bulunur, **özel bölüm dahil** (`foo.github.io` kendi başına kayıtlı domain sayılır).
5. Allowlist: kayıtlı domain TR listesinde, resmi ikinci düzeyde (`gov.tr, pol.tr, tsk.tr, edu.tr, bel.tr, k12.tr`),
   bir markanın resmi domainlerinde, küresel tabanda veya Tranco'da ise → skor 0, `ALLOWLISTED:<kaynak>`.
   **Barındırma platformları ve kısaltıcılar Tranco'dan gelse bile allowlist sayılmaz.**
6. Sinyaller toplanır, her sinyal türü en fazla bir kez sayılır. Skor = `1 − Π(1 − ağırlık)` (her sinyal riski artırır, toplam 1'i geçmez).

| Kod | Ne zaman | Ağırlık |
|---|---|---|
| `BRAND_LOOKALIKE:<marka>` | Homoglyph normalize sonrası bir host parçası marka anahtarına **tam** eşit (g00gle, e-dev1et) | 0.70 |
| `BRAND_IMPERSONATION:<marka>` | Marka anahtarı host'ta geçiyor ama kayıtlı domain o markanın resmi domaini değil | 0.55 |
| `MIXED_SCRIPT` | Punycode çözülünce aynı etikette Latin + Kiril/Yunan karışımı | 0.45 |
| `BRAND_FUZZY:<marka>` | Normalize sonrası Levenshtein ≤1 veya Jaro-Winkler ≥0.92 (yalnızca ≥5 karakterli, `fuzzy` işaretli anahtarlar) | 0.45 |
| `AT_SIGN_IN_URL` | URL'de userinfo | 0.40 |
| `IP_HOST` | Genel IP adresi | 0.35 |
| `SUSPICIOUS_TLD:.xyz` | `risky_tlds.json` | 0.20 |
| `EXCESSIVE_SUBDOMAINS` | Kayıtlı domain öncesi ≥4 etiket | 0.15 |
| `SCAM_KEYWORD:<kelime>` | Host'ta odeme, borc, ceza, iade, sorgu, giris, guncelle, dogrulama… | 0.15 |
| `HOSTED_ON_SHARED_PLATFORM` | Kayıtlı domain bir barındırma platformunun altında | 0.10 |
| `URL_SHORTENER` | Kısaltıcı domain (nihai adres zaten ayrıca kontrol edilir) | 0.10 |
| `LONG_HOST` | Host > 50 karakter | 0.10 |
| `IDN_DOMAIN` | Punycode var, karışık alfabe yok (Türkçe karakterli meşru domainler) | 0.05 |

**Marka eşleşmesi:** host etiketleri `.` ve `-` ile parçalara bölünür; ayrıca tiresiz birleşik etiket de karşılaştırılır.
`brands.json`'da her anahtarın modu vardır:
- `exact_token` (varsayılan; kısa/genel anahtarlar: ptt, hgs, kgm, bkm, qnb, apple): parça tam eşit olmalı
  **veya** parça "anahtar + scam kelimesi" / "scam kelimesi + anahtar" biçiminde olmalı (`pttodeme`).
- `substring` (yalnızca ayırt edici anahtarlar: edevlet, hepsiburada, trendyol, sahibinden, garantibbva, yapikredi,
  ziraatbankasi, isbank, akbank, vakifbank, halkbank, denizbank, paypal, netflix, microsoft…): birleşik etikette geçmesi yeter.
- `fuzzy: true` olan anahtarlar ayrıca `BRAND_FUZZY` için denenir.

**Marka sinyali önceliği (tek kural):**
- `BRAND_LOOKALIKE` yalnızca homoglyph normalizasyonu parçayı gerçekten **değiştirdiyse** ve sonuç anahtara eşitse tetiklenir
  (`ptt` zaten `ptt` ise bu IMPERSONATION'dır, LOOKALIKE değil).
- Marka sinyalleri tek bir aile sayılır: host başına, tüm markalar arasında yalnızca **en güçlü tek** marka sinyali skora girer
  (LOOKALIKE > IMPERSONATION > FUZZY; eşitlikte brands.json sırası). Diğer eşleşen markalar ne skora ne `reasons[]`'a
  girer — skor ve gerekçe aynı listeden gelir, böylece iki dil arasında parite basit kalır.
Genel kelimeler (ör. "garanti", "turkiye", "ing") substring olarak **kullanılmaz** (garantiliurun.com yanlış alarm olur).

**Beklenen örnek kararlar** (url_cases.json'a girer):
- `ptt-odeme-tr.xyz` → 0.55+0.15+0.20 → ~0.69 BLOCK
- `hgs.ptt.gov.tr.odeme-panel.cfd` → impersonation+subdomain+TLD+scam → ~0.74 BLOCK
- `g00gle.com` → 0.70 BLOCK · `goggle.com` → fuzzy 0.45 WARN
- `turkiye.gov.tr`, `www.ptt.gov.tr`, `hgsmusteri.ptt.gov.tr` → ALLOW
- `foo.github.io` → 0.10 ALLOW · `ptt-borc.github.io` → 1−(0.45·0.85·0.90)=0.656 → 0.66 BLOCK
- `bit.ly/xyz` → 0.10 ALLOW · `http://127.0.0.1:3000` ve `http://localhost:5173` → ALLOW, sinyalsiz

Ağırlıklar başlangıç değeridir. Ana doküman bölüm 8 gereği ML gelene kadar mod `heuristic`'tir.

### 6.4 DOM kuralları (dom_rules.py)
Daemon tarafındaki DOM skoru, URL skoruyla aynı formülle birleştirilir. Sayfa bütününe karar verir (sarı şerit / engel sayfası).
Domain allowlist'teyse DOM sinyalleri skorlanmaz.

| Kod | Koşul | Ağırlık |
|---|---|---|
| `INSECURE_FORM` | Hassas alan + `is_https=false` | 0.50 |
| `CARD_FORM_ON_UNTRUSTED_DOMAIN` | Kart/CVV/SKT alanı | 0.45 |
| `PASSWORD_FORM_WITH_BRAND:<marka>` | Şifre alanı + `brand_hits` dolu | 0.45 |
| `TCKN_FORM_ON_UNTRUSTED_DOMAIN` | TCKN alanı | 0.40 |
| `BRAND_CONTENT_MISMATCH:<marka>` | `brand_hits` dolu **ve** herhangi bir hassas alan var | 0.35 |
| `SMS_CODE_FORM_ON_UNTRUSTED_DOMAIN` | SMS/OTP alanı | 0.35 |
| `FORM_ACTION_EXTERNAL` | Hassas alan içeren formun action'ı başka kayıtlı domain | 0.20 |

### 6.5 FEATURE_DICTIONARY.v1.json
Faz 3'teki ML modelinin bekleyeceği sabit öznitelik vektörünün sözleşmesidir; Faz 1'de yalnızca **tanımlanır ve doğrulanır**,
model yoktur. Her kayıt: `name, index, type (bool|int|float|category), range, source (url|dom|tls|visual), phase (1|2|3), description`.
~40 öznitelik: Faz 1'de hesaplanabilenler (URL uzunluğu, host uzunluğu, etiket sayısı, entropi, rakam oranı, tire sayısı, punycode,
karışık alfabe, IP host, userinfo, riskli TLD, kısaltıcı, barındırma platformu, scam kelime sayısı, marka sinyal türü, DOM hassas alan
bayrakları, form action dış, https…) ve sonraki fazlarınkiler (yönlendirme sayısı, TLS tutarlılığı, harici script oranı, görsel benzerlik…).
Dosyada `version` ve `sha256` alanı vardır. Faz 1 testi: dosya şemaya uyar, index'ler 0..N-1 sürekli ve benzersiz.
Daemon Faz 1'de bu vektörü üretmez (Faz 3'te `ml/features.py` ile gelir).

## 7. Eklenti (Chrome/Edge MV3)

### 7.1 Gezinme kontrolü (background.ts)
- `webNavigation.onBeforeNavigate` (frameId 0, http/https) ile erken kontrol; `onCommitted` ile yönlendirme
  sonrası nihai adres farklı bir host'a gittiyse yeniden kontrol (`source:"redirect"`).
- Sıra: kullanıcı istisnası → oturum önbelleği (`chrome.storage.session`, 10 dk) → daemon (300 ms zaman aşımı) → hata/zaman aşımında `offline_rules.ts`.
- **BLOCK:** karar ayrıntısı rastgele bir id ile `chrome.storage.session`'a yazılır; sekme `blocked.html?id=<id>` adresine çevrilir
  (URL sorgu dizesine konmaz → tarayıcı geçmişine sızmaz).
- **WARN:** karar o sekme için saklanır; content script hazır olunca sarı şerit gösterilir ve o sayfada hassas form gönderimi kilitlenir.
- **Sayfa yüklendikten sonra gelen BLOCK** (`/v1/check/dom` veya `onCommitted` yeniden kontrolü): her zaman aynı yol — sekme
  `blocked.html`'e çevrilir (sayfanın scriptleri durur, tek tip davranış). Sayfa içi kırmızı overlay yalnızca form kalkanı içindir.
- **Çevrimdışı modda DOM skorlaması yoktur** (DOM kuralları TS'ye taşınmaz); o durumda korumayı form kalkanı sağlar.
  Bu bilinçli bir sınırdır, THREAT_MODEL.md'ye yazılır.
- **Geçiş izni ("yine de devam et", kalıcı güven seçilmeden):** kapsam = o **sekme + kayıtlı domain**, sekme kapanana veya
  30 dk dolana kadar (`storage.session`). Bu süre içinde aynı domain için gezinme, yönlendirme ve DOM kontrolleri o sekmede
  tekrar engel üretmez; başka bir domaine geçilirse normal kontrol sürer.
- Daemon sağlığı: açılışta ve `chrome.alarms` ile her dakika `/health`. Kapalıysa rozet gri "OFF", ipucu "Yerel Motor Kapalı";
  eklenti çevrimdışı kurallar + form kalkanıyla çalışmaya devam eder, interneti asla kilitlemez.
- Rozet: WARN sarı "!", BLOCK kırmızı.

### 7.2 Çevrimdışı kurallar (offline_rules.ts)
- 6.3'teki algoritmanın birebir TS karşılığı. PSL için `tldts` (paket içi liste, ağ yok, `allowPrivateDomains:true`).
- Veri: `brand-vault/` JSON'ları derleme anında pakete kopyalanır. Tranco'nun yalnızca **ilk 10K**'sı eklentiye gömülür
  (boyut); daemon 100K kullanır. Bu nedenle çevrimdışı modda bazı ALLOWLISTED sonuçları farklı olabilir; parite testi
  Tranco'ya bağlı olmayan örneklerle yapılır.

### 7.3 Canlı form kalkanı (content.ts) — Katman 4
`all_frames: true`, `run_at: document_start`. Ödeme iframe'i allowlist'teki bir domainden geliyorsa (PayTR, iyzico…) o çerçeve güvenilirdir.

**Alan tanıma (field_classifier.ts):** `autocomplete` (cc-number, cc-csc, cc-exp, one-time-code, current-password, new-password),
`type=password`, ve name/id/placeholder/aria-label/bağlı `<label>` metninde Türkçe+İngilizce desenler
(kart/card/kredi; cvv/cvc/güvenlik kodu; skt/son kullanma/exp; tc/t.c./kimlik/tckn; sms/doğrulama kodu/onay kodu/otp/tek kullanımlık).
Türler: CARD, CVV, EXPIRY, TCKN, SMS_CODE, PASSWORD.
**Değer deseni:** `input` olayında değer yalnızca o an bellekte kontrol edilir — Luhn geçerli 13–19 hane → CARD,
algoritması geçerli 11 hane → TCKN. Sonuç boolean; değer hiçbir yere yazılmaz, loglanmaz, gönderilmez.

**Güvenilir domain** = allowlist veya kullanıcı istisnası. Güvenilmeyen domainde politika (**Ahmet'in onayladığı kural**):
- CARD / CVV / EXPIRY / TCKN / SMS_CODE alanına **odaklanma** veya desen tespiti → **kırmızı kalkan**.
- PASSWORD → yalnızca (sayfada marka eşleşmesi var **ve** domain o markanın resmi domaini değil) **veya** sayfanın URL skoru ≥0.31 ise kırmızı kalkan;
  aksi hâlde **sessiz**.
- Hassas alan içeren formun `submit`'i (capture aşamasında) yukarıdaki koşullarda `preventDefault` + kırmızı kalkan.
- Kalkan açılırken alan `blur` edilir; desenle sonradan yakalanan değer alandan temizlenir.
- Kalkandan "yine de devam et" ile geçilirse 7.1'deki geçiş izni oluşur: aynı sekme+domainde kalkan ve WARN form kilidi
  tekrar çıkmaz (kalıcı güven gerekmez). Böylece meşru bir küçük mağazada kullanıcı tek bir bilinçli onayla ilerler.
- Not: TR e-ticaretinin çoğu kart alanını PayTR/iyzico gibi allowlist'teki bir iframe'den gösterir; o çerçeve güvenilir
  sayıldığı için kalkan çıkmaz. Kendi domaininde ham kart alanı isteyen site zaten daha şüphelidir.

**Marka eşleşmesi (sayfa içeriği):** `document.title`, görünür başlıklar (h1–h3), `img[alt]`, logo/favicon `alt`/`title` metinlerinde
`brands.json` anahtarları (sayfa içi metin eşleşmesi; birkaç yüz KB'ı aşmayacak şekilde sınırlı tarama).
Sinyaller DOMContentLoaded'da ve `MutationObserver` ile (500 ms debounce) toplanır, background üzerinden `/v1/check/dom`'a gider.
Kalkan kararı yereldir ve daemon'ı beklemez.

### 7.4 Uyarı arayüzü
- **Kırmızı (engel sayfası ve form kalkanı):** tam ekran, opak, sade Türkçe başlık ("DUR!"), `reason_texts_tr.json`'dan
  üretilen 1–3 madde gerekçe (ör. "Bu site (hgs-borc-sorgu.xyz) resmi HGS/PTT adresi değildir.").
  Birincil buton: "Bu sayfadan çık" (geri / boş sayfa). İkincil: "Riski anlıyorum, yine de devam et" — 5 sn geri sayım +
  onay kutusu sonrası aktif; isteğe bağlı "Bu siteye her zaman güven" kutusu → kayıtlı domain `chrome.storage.local`'a istisna olarak eklenir.
- **Sarı şerit:** sayfanın üstünde, Shadow DOM içinde (sayfa CSS'i bozamaz), gerekçe + kapatma; hassas form gönderimi kilitli.
- **Popup:** daemon durumu, açık sekmenin kararı ve gerekçeleri, istisna listesi (silinebilir).

## 8. Gizlilik özeti
- URL'ler: daemon belleğinde kısa süreli önbellek; diske yazılmaz, varsayılan logda yok.
- Eklenti: oturum önbelleği `storage.session` (tarayıcı kapanınca silinir); kalıcı olan yalnızca kullanıcı istisnası domainleri.
- Form değerleri: hiçbir koşulda saklanmaz/gönderilmez.
- Tranco ve (gerekirse) PSL indirmesi yalnızca kurulumda, `tools/fetch_tranco.py` ile, kullanıcı onayıyla.

## 9. Test stratejisi
- **Python (pytest):** her sinyal için birim testi; `url_cases.json` paritesi; Host/Origin koruması; 127.0.0.1 dışı host reddi;
  şemada fazla alan (ör. değer sızdırma denemesi) reddi; soket yaması ile sıfır dış bağlantı testi;
  hız: lexical analiz ortalama < 2 ms (1000 örnek).
- **TypeScript (vitest + jsdom):** Luhn, TCKN, alan sınıflandırıcı, çevrimdışı kurallar + aynı `url_cases.json`.
- **Uçtan uca (elle):** Chrome `*.localhost` adreslerini 127.0.0.1'e çözer; `testdata/pages/` sahte sayfaları
  `python -m http.server --bind 127.0.0.1` ile `http://hgs.ptt.gov.tr.odeme-panel.localhost:8000/` gibi adreslerden açılır.
  Kontrol listesi: engel sayfası, sarı şerit, kart alanında kalkan, şifre alanında sessiz/kırmızı ayrımı, daemon kapalıyken "OFF".

## 10. Kararlar ve kalanlar
**Ahmet'in kararları:** Faz 0+1 kapsamı; ana dokümandaki mimari ve eşikler; şifre alanı politikası (7.3).
**Tasarımcının kararları (düzeltilebilir):** Yaklaşım A; sinyal ağırlıkları; barındırma platformlarının allowlist dışı tutulması;
Origin/Host koruması; engel ayrıntısının URL yerine storage'da taşınması; eklentide Tranco 10K; loopback/localhost muafiyeti;
kısaltıcının düşük ağırlık alması (nihai adres zaten kontrol edildiği için); sonraki faz klasörlerinin şimdi açılmaması;
marka sinyali önceliği (6.3); FEATURE_DICTIONARY içeriği (6.5); yükleme sonrası BLOCK'un her zaman engel sayfasına gitmesi,
çevrimdışı modda DOM skorlaması olmaması ve geçiş izni kapsamı (7.1).
**Uygulayıcıya bırakılanlar:** Vite'ın MV3 çoklu giriş yapılandırması (content script tek dosya/IIFE), dosya içi modül bölümlemesi,
TR allowlist ve 50+ markanın tam listesinin derlenmesi (bölüm 6.3 kurallarına uyarak), reason metinlerinin üslubu.
