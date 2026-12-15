# VigilLocal — Faz 0 + Faz 1 Tasarım Dokümanı (Revizyon 2: Rust çekirdek)

Tarih: 2026-12-15 · Durum: Onaylandı (Ahmet). Rev 2: çekirdek dili Rust oldu (soru-cevap turu).
Üst referanslar:
- Kullanıcının "VigilLocal Proje Bağlamı ve Teknik Araştırma Dokümanı" (bu dokümanda "ana doküman").
- `docs/ROADMAP.md`.

## 1. Amaç ve neden

VigilLocal, Türkiye'deki yaygın dolandırıcılık bağlantılarını kullanıcı kart, şifre, T.C. kimlik veya SMS kodu girmeden **önce** yakalayan, %100 yerel çalışan bir güvenlik sistemidir. Hedeflenen vakalar: sahte HGS/PTT borç ödeme, kargo ücreti, e-Devlet, banka girişi, sahte e-ticaret. Hiçbir URL, DOM veya kullanıcı girdisi dışarı çıkmaz. Ahmet bu projeyi kendisi dolandırıldığı için yapıyor; yanlış "güvenli" kararı en pahalı hatadır.

Uzun vadede VigilLocal arka planda çalışan bir uygulamadır. PC'de ve telefonda tarayıcı, uygulama linkleri, tüm bağlantılar, mesaj metinleri ve QR kanallarını korur (ROADMAP). Bu yüzden analiz mantığı **tek bir Rust çekirdeğinde** yaşar ve her platform onu kullanır.

Faz 0 + Faz 1'in hedefi: **günlük kullanımda gerçek koruma sağlayan ilk çalışan MVP.**
- Faz 0: iskelet, veri dosyaları, API sözleşmesi, öznitelik sözlüğü.
- Faz 1: Katman 1 (URL/domain kural motoru) ve Katman 4 (canlı form/kart kalkanı) ile kırmızı/sarı uyarı arayüzü. Bunlara Chrome/Edge MV3 eklentisi ve testler eşlik eder.

## 2. Hedefler, hedef olmayanlar, anti-hedefler

**Hedefler**
- `vigil-core` (Rust kütüphanesi): allowlist, marka taklidi, harf hilesi (homoglyph/punycode), yapısal sinyaller ve DOM sinyalleri. Çıktı 0–1 skor ve `reasons[]`.
- `vigil-daemon` (Rust, axum): yalnızca `127.0.0.1:8765`. Uçlar: `/health`, `/v1/check/url`, `/v1/check/dom`.
- `vigil-wasm`: çekirdeğin WebAssembly paketi. Eklenti, daemon kapalıyken **aynı çekirdekle** çalışır, ikinci bir kural kopyası yoktur.
- Eklenti: gezinme kontrolü, engel sayfası, sarı uyarı şeridi, canlı form kalkanı.

**Hedef olmayanlar (bu fazlarda yapılmayacak)**
- Tepsi simgesi, otomatik başlatma, link yakalayıcı ve güncelleme kanalı (Faz 2).
- Sandbox (Faz 3), ONNX/ML ve görsel analiz (Faz 4), DNS filtresi ve mesaj metni (Faz 5), mobil (Faz 6–7).
- Kalıcı veritabanı (önbellek bellekte), Firefox, mağaza yayını, Türkçe dışı arayüz.
- Sonraki fazların klasörleri veya boş modülleri şimdi oluşturulmaz.

**Anti-hedefler (teknik olarak çalışsa bile başarısızlık sayılır)**
- Çalışma anında herhangi bir dış ağ bağlantısı. Çekirdek crate'inin ağ bağımlılığı olmamalı.
- Kullanıcının yazdığı kart/CVV/TCKN/şifre/SMS kodunun saklanması, loglanması veya daemon'a gönderilmesi.
- Daemon kapalıyken interneti kilitlemek.
- Alarm yorgunluğu: sıradan sitelerde, forumlarda, küçük sitelerde ve yerel geliştirme sunucularında uyarı yağdırmak.
- Ziyaret edilen URL'lerin varsayılan olarak diske veya loga yazılması.

## 3. Kısıtlar

- Rust 1.98 (stable), `wasm32-unknown-unknown`, wasm-pack 0.15. Node 24 (eklenti). Python 3.11 yalnızca araçlar için. Windows 11. Chrome ve Edge MV3.
- Ana dokümandaki kırmızı çizgiler (bölüm 8) aynen geçerlidir. Özetle:
  1. Daemon yalnızca 127.0.0.1'de dinler. Hiçbir URL, ekran görüntüsü, DOM veya kullanıcı girdisi dışarı gönderilmez.
  2. Form kalkanı yazılan değerleri tutmaz, loglamaz, göndermez. Yalnızca tarayıcı içinde anlık desen kontrolü yapar ve boolean sonuç kullanır.
  3. Faz 3 sandbox kuralları bu fazda kapsam dışıdır.
  4. Fail-safe: daemon kapalıysa eklenti interneti kilitlemez. Çevrimdışı çekirdek (WASM) ve form kalkanıyla çalışır, ikonda "Yerel Motor Kapalı" gösterir.
  5. FEATURE_DICTIONARY değişirse ONNX modeli yeniden eğitilmeden prodüksiyon kararı veremez. Faz 1'de model yoktur; mod her zaman `heuristic`.
- Karar eşikleri (ana doküman bölüm 4): skor iki ondalığa yuvarlanır. `< 0.31` ALLOW, `0.31–0.65` WARN, `≥ 0.66` BLOCK.
- MV3 sayfa yüklenmesini bekletemez. Engelleme, gezinme başlar başlamaz sekmeyi uyarı sayfasına çevirerek yapılır. Sahte sayfa çok kısa süre görünebilir (THREAT_MODEL.md).

## 4. Yaklaşımlar

| Yaklaşım | Artı | Eksi |
|---|---|---|
| **A. Rust çekirdek; daemon native, eklenti WASM** (seçilen, Rev 2) | Kural mantığı tek kopya. Mobil (uniffi) ve PC arka plan uygulaması aynı çekirdeği kullanır. Az bellek | Rust'ta geliştirme biraz daha yavaş. WASM paketleme adımı var |
| B. Python daemon + TS çevrimdışı kopya + ortak test örnekleri (Rev 1) | Faz 1 en hızlı | Mobil gelince üçüncü kopya gerekir ya da Rust'a taşınıp kod çöpe gider |
| C. Her yerde TypeScript (Node daemon, React Native) | Tek dil | Mobil arka plan servislerinde JS zor ve bellek ağır |

Seçim **A**, Ahmet onayladı. DOM'a özgü kodlar eklentide TypeScript olarak kalır: form kalkanı, alan sınıflandırma, Luhn/TCKN desen kontrolü.

## 5. Klasör yapısı

```
VigilLocal/
├── Cargo.toml                   # workspace: crates/vigil-core, vigil-daemon, vigil-wasm
├── brand-vault/                 # Ortak veri (tek kaynak); her dosyada "version" alanı
│   ├── tr_allowlist.json        # Resmi TR kurum/banka/kargo/ödeme domainleri + resmi ikinci düzeyler (gov.tr…)
│   ├── global_allowlist.json    # Elle seçilmiş ~200 küresel büyük domain
│   ├── brands.json              # 50+ marka: id, ad, resmi domainler, anahtar kelimeler + eşleşme modu
│   ├── homoglyphs.json          # Türkçe katlama + harf hilesi tablosu
│   ├── risky_tlds.json · shorteners.json · hosting_platforms.json · scam_keywords.json
│   ├── reason_texts_tr.json     # Gerekçe kodu → sade Türkçe şablon
│   └── tranco/                  # tranco_top100k.txt (gitignore), kurulumda onayla indirilir
├── testdata/
│   ├── url_cases.json           # URL örnekleri + beklenen karar
│   └── pages/                   # Uçtan uca deneme için sahte sayfalar
├── crates/
│   ├── vigil-core/              # Ağsız saf kütüphane: vault, url_parse, allowlist, lexical, dom_rules, scoring
│   ├── vigil-daemon/            # axum HTTP servisi (127.0.0.1), host/origin koruması, önbellek
│   └── vigil-wasm/              # wasm-bindgen sarmalayıcı: checkUrl, isTrustedHost
├── extension/                   # Chrome/Edge MV3, TypeScript + Vite; wasm paketi src/wasm/ altına üretilir
├── tools/fetch_tranco.py        # Tek seferlik indirme (kullanıcı onayıyla)
└── docs/ ARCHITECTURE.md · API.md · FEATURE_DICTIONARY.v1.json · THREAT_MODEL.md · ROADMAP.md
```

## 6. Çekirdek ve daemon

### 6.1 Ağ ve erişim güvenliği (daemon)
- Dinleme adresi koda sabitlenmiştir: `127.0.0.1`. Config başka bir adres kabul etmez.
- **Host kontrolü:** `Host` başlığı yalnızca `127.0.0.1:8765` veya `localhost:8765` olabilir (DNS rebinding önlemi). Tüm uçlarda geçerlidir.
- **Origin kontrolü:** `/v1/*` yalnızca `chrome-extension://<32 harf a-p>` kabul eder.
  - İsteğe bağlı sabit eklenti ID listesi (`VIGIL_ALLOWED_EXTENSION_IDS`) tanımlanabilir.
  - Origin'siz istek 403 alır. Geliştirme için `VIGIL_DEV_ALLOW_NO_ORIGIN=1` var.
  - `/health` Origin istemez.
- CORS yalnızca izinli origin'e yanıt verir. Gövde sınırı 16 KB, URL en fazla 4096 karakter.
- Varsayılan log URL içermez, yalnızca karar ve süre yazar. `VIGIL_DEBUG_LOG_URLS=1` ile açılır.
- Sıfır dış bağlantı:
  - `vigil-core` hiçbir ağ crate'ine bağımlı değildir (bir test `cargo tree` ile doğrular).
  - PSL listesi derleme anında gömülüdür.
  - Brand-vault verisi `include_str!` ile gömülür; ileride güncelleme paketleri aynı yapıya yüklenir.

### 6.2 API (ayrıntı docs/API.md'de)
- `GET /health` → `{status:"ok", version, rules_version, mode:"heuristic", tranco_loaded:bool}`
- `POST /v1/check/url` ← `{url, source?: "navigation"|"redirect"|"manual"}`
- `POST /v1/check/dom` ← `{url, signals:{has_card_field, has_cvv_field, has_expiry_field, has_tckn_field, has_sms_code_field, has_password_field, form_action_external, is_https, brand_hits:[brand_id]}}`
  - Yalnızca evet/hayır ve marka id'leri taşır; **hiçbir alan değeri yok**.
  - Fazladan alan reddedilir (`deny_unknown_fields`).
- Ortak yanıt: `{verdict, score, reasons:["CODE:detay"], host, registrable_domain, matched_brand?, rules_version, latency_ms}`
- Önbellek: bellekte TTL'li LRU (5000 kayıt, 10 dk). Diske yazılmaz.

### 6.3 URL analizi (vigil-core::lexical) — algoritma
1. URL, WHATWG kurallarıyla ayrıştırılır (`url` crate'i; tarayıcıyla aynı sonuç). Yalnızca `http/https` analiz edilir, diğerleri analiz dışıdır.
2. Host küçük harfe çevrilir, sondaki nokta atılır. Userinfo (`@`) varsa `AT_SIGN_IN_URL`.
3. IP host (ondalık/hex biçimleri WHATWG ile IPv4'e çevrilir) → `IP_HOST`. **İstisna:** loopback/özel IP ve tam `localhost` sinyal üretmez.
4. Kayıtlı domain PSL ile bulunur, **özel bölüm dahil** (`foo.github.io` kendi başına kayıtlı domain). Listede olmayan TLD'de son etiket suffix sayılır (PSL `*` kuralı; `x.localhost` → `x.localhost`).
5. Allowlist kontrolü. Kayıtlı domain şunlardan birindeyse skor 0 ve `ALLOWLISTED:<kaynak>`:
   - TR listesi,
   - resmi ikinci düzeyler (`gov.tr, pol.tr, tsk.tr, edu.tr, bel.tr, k12.tr`),
   - bir markanın resmi domainleri,
   - küresel taban,
   - Tranco.

   **İstisna:** host bir barındırma platformu altındaysa (host soneki eşleşmesi, ör. `docs.google.com`) veya kısaltıcıysa allowlist sayılmaz.
6. Sinyaller toplanır; her sinyal türü en fazla bir kez sayılır. Skor = `1 − Π(1 − ağırlık)`.

| Kod | Ne zaman | Ağırlık |
|---|---|---|
| `BRAND_LOOKALIKE:<marka>` | Homoglyph normalizasyonu parçayı değiştirdi ve sonuç marka kuralıyla eşleşti (g00gle, е-devlet) | 0.70 |
| `BRAND_IMPERSONATION:<marka>` | Marka anahtarı host'ta ham olarak geçiyor ama kayıtlı domain o markanın resmi domaini değil | 0.55 |
| `MIXED_SCRIPT` | Punycode çözülünce aynı etikette Latin + Kiril/Yunan karışımı | 0.45 |
| `BRAND_FUZZY:<marka>` | Levenshtein ≤1 veya Jaro-Winkler ≥0.92 (yalnızca ≥5 karakterli, `fuzzy` işaretli anahtarlar) | 0.45 |
| `AT_SIGN_IN_URL` | URL'de userinfo | 0.40 |
| `IP_HOST` | Genel IP adresi | 0.35 |
| `SUSPICIOUS_TLD:.xyz` | `risky_tlds.json` | 0.20 |
| `EXCESSIVE_SUBDOMAINS` | Kayıtlı domain öncesi ≥4 etiket | 0.15 |
| `SCAM_KEYWORD:<kelime>` | Host'ta odeme, borc, ceza, iade, sorgu, giris… | 0.15 |
| `HOSTED_ON_SHARED_PLATFORM` | Host bir barındırma platformunun altında | 0.10 |
| `URL_SHORTENER` | Kısaltıcı domain (nihai adres ayrıca kontrol edilir) | 0.10 |
| `LONG_HOST` | Host > 50 karakter | 0.10 |
| `IDN_DOMAIN` | Punycode var, karışık alfabe yok | 0.05 |

**Marka eşleşmesi:**
- Her etiket Türkçe ASCII katlamadan geçer (ı→i, ş→s, ğ→g, ü→u, ö→o, ç→c). Ardından `-` ile parçalara bölünür; ayrıca tiresiz birleşik etiket de karşılaştırılır.
- `exact_token` modu (kısa/genel anahtarlar): bir parça anahtara eşittir, ya da `anahtar+scam`/`scam+anahtar` biçimindedir (`pttodeme`), ya da birleşik etiket anahtara eşittir.
- `substring` modu (yalnızca ayırt edici, ≥5 harfli anahtarlar): anahtarın birleşik etikette geçmesi yeterli.
- Genel kelimeler ("garanti", "turkiye", "ing") substring olamaz.

**Marka sinyali önceliği:**
- LOOKALIKE yalnızca homoglyph adımı parçayı **değiştirdiyse** tetiklenir.
- Host başına, tüm markalar arasında **en güçlü tek** marka sinyali skora girer. Sıra: LOOKALIKE > IMPERSONATION > FUZZY; eşitlikte brands.json sırası.
- Diğer marka eşleşmeleri ne skora ne `reasons[]`'a girer.

**Beklenen örnek kararlar** (url_cases.json'a girer):
- `ptt-odeme-tr.xyz` → 0.69 BLOCK
- `hgs.ptt.gov.tr.odeme-panel.cfd` → ~0.74 BLOCK
- `g00gle.com` → 0.70 BLOCK; `goggle.com` → 0.45 WARN
- `turkiye.gov.tr`, `www.ptt.gov.tr`, `hgsmusteri.ptt.gov.tr` → ALLOW
- `foo.github.io` → 0.10 ALLOW; `ptt-borc.github.io` → 0.66 BLOCK
- `bit.ly/xyz` → 0.10 ALLOW
- `http://127.0.0.1:3000` ve `http://localhost:5173` → ALLOW, sinyalsiz
- `garantiliurun.com`, `aptteknik.com` → ALLOW (yanlış marka alarmı yok)

Ağırlıklar başlangıç değeridir. Ahmet'in yaşadığı gerçek vakanın linki, kişisel bilgiler çıkarılarak geldiğinde ilk gerçek test örneği olarak eklenir.

### 6.4 DOM kuralları (vigil-core::dom_rules)
DOM skoru URL skoruyla aynı formülle birleşir ve sayfanın bütününe karar verir. Domain allowlist'teyse DOM sinyalleri skorlanmaz. Kaynağı belirsiz `brand_hits` atılır: bilinmeyen id'ler ve sayfanın kendi resmi markası.

| Kod | Koşul | Ağırlık |
|---|---|---|
| `INSECURE_FORM` | Hassas alan var ve `is_https=false` | 0.50 |
| `CARD_FORM_ON_UNTRUSTED_DOMAIN` | Kart/CVV/SKT alanı | 0.45 |
| `PASSWORD_FORM_WITH_BRAND:<marka>` | Şifre alanı + marka | 0.45 |
| `TCKN_FORM_ON_UNTRUSTED_DOMAIN` | TCKN alanı | 0.40 |
| `BRAND_CONTENT_MISMATCH:<marka>` | Marka var ve herhangi bir hassas alan var | 0.35 |
| `SMS_CODE_FORM_ON_UNTRUSTED_DOMAIN` | SMS/OTP alanı | 0.35 |
| `FORM_ACTION_EXTERNAL` | Hassas alanlı form başka bir kayıtlı domaine gönderiyor | 0.20 |

### 6.5 FEATURE_DICTIONARY.v1.json
Faz 4'teki ML modelinin bekleyeceği sabit öznitelik vektörünün sözleşmesidir. Faz 1'de yalnızca **tanımlanır ve doğrulanır**.
- Her kayıt şu alanları taşır: `name, index, type (bool|int|float|category), range, source (url|dom|tls|visual), phase, description`.
- Toplam ~40 öznitelik.
- Dosyada `version` ve `sha256` bulunur. Testler şemayı, index sürekliliğini ve hash'i doğrular.

## 7. Eklenti (Chrome/Edge MV3)

### 7.1 Gezinme kontrolü (background.ts)
- `onBeforeNavigate` (frameId 0) ile erken kontrol yapılır. `onCommitted` ile nihai adres başka bir host'a gittiyse yeniden kontrol edilir (`source:"redirect"`).
- Kontrol sırası:
  1. kullanıcı istisnası,
  2. geçiş izni,
  3. oturum önbelleği (10 dk),
  4. daemon (300 ms zaman aşımı),
  5. hata ya da zaman aşımında **WASM çekirdek** (`checkUrl`).
- **BLOCK:** ayrıntı rastgele bir id ile `storage.session`'a yazılır, sekme `blocked.html?id=<id>` adresine çevrilir. URL sorgu dizesine konmaz, böylece tarayıcı geçmişine sızmaz.
- **WARN:** sarı şerit gösterilir ve o sayfada hassas form gönderimi kilitlenir.
- **Sayfa yüklendikten sonra gelen BLOCK** (DOM kontrolü veya yönlendirme): her zaman `blocked.html`.
- **Çevrimdışı modda DOM skorlaması yok.** Bu bilinçli bir sınır; korumayı form kalkanı sağlar.
- **Geçiş izni** ("yine de devam et", kalıcı güven seçilmeden): o sekme ve kayıtlı domain için, sekme kapanana ya da 30 dk dolana kadar geçerlidir.
- Daemon sağlığı her dakika kontrol edilir. Daemon kapalıysa:
  - rozet gri "OFF" olur ve "Yerel Motor Kapalı" yazar,
  - daemon'a istek atılmaz, çevrimdışı çekirdek kullanılır.
- Rozet: WARN sarı "!", BLOCK kırmızı.

### 7.2 Çevrimdışı çekirdek
- `vigil-wasm` paketi eklentiye gömülür. Background service worker bunu `wasm-unsafe-eval` CSP'siyle yükler.
- İçerdiği veriler: brand-vault ve Tranco'nun ilk 10K'sı (boyut nedeniyle). Daemon 100K kullanır.
- Content script'in kendi çerçevesinin güvenilir olup olmadığını öğrenmesi için background'a `IS_TRUSTED` mesajı gönderilir.

### 7.3 Canlı form kalkanı (content.ts) — Katman 4
`all_frames: true` ve `run_at: document_start` ile çalışır. Allowlist'teki bir domainden gelen ödeme iframe'i (PayTR, iyzico…) güvenilirdir.

**Alan tanıma:**
- Kaynaklar: `autocomplete`, `type=password`, ad/id/placeholder/aria-label ve `<label>` metni (Türkçe ve İngilizce desenler).
- Türler: CARD, CVV, EXPIRY, TCKN, SMS_CODE, PASSWORD.

**Değer deseni:**
- Luhn'dan geçen 13–19 hane → CARD. Algoritmadan geçen 11 hane → TCKN.
- Değer yalnızca o an bellekte kontrol edilir; sonuç boolean'dır.

**Güvenilmeyen domainde politika (Ahmet'in onayladığı kural):**
- CARD / CVV / EXPIRY / TCKN / SMS_CODE → **kırmızı kalkan**.
- PASSWORD → yalnızca iki durumda kırmızı: sayfada marka eşleşmesi var ve domain o markanın resmi domaini değil, **veya** URL skoru ≥0.31. Aksi hâlde **sessiz**.
- `submit` (capture aşamasında) aynı koşullarda engellenir.
- Kalkan açılınca alan `blur` edilir. Desenle sonradan yakalanan değer silinir.
- "Yine de devam et" geçiş izni oluşturur (7.1).

TR e-ticaretinin çoğu kart alanını allowlist'teki bir ödeme iframe'inden gösterir. Kendi domaininde ham kart alanı isteyen site zaten daha şüphelidir.

**Marka eşleşmesi (sayfa içeriği):**
- Kaynaklar: `document.title`, h1–h3, `img[alt|title]`.
- Sınırlar: en fazla 300 öğe ve 50.000 karakter.
- Sinyaller DOMContentLoaded'da ve MutationObserver ile (500 ms debounce) toplanıp gönderilir.
- Kalkan kararı yereldir; daemon beklenmez.

### 7.4 Uyarı arayüzü
- **Kırmızı:** tam ekran ve opak. Başlık "DUR!", altında 1–3 madde sade Türkçe gerekçe.
  - Birincil buton: "Bu sayfadan çık".
  - İkincil buton: "Riski anlıyorum, yine de devam et". Onay kutusu ve 5 sn geri sayımdan sonra aktif olur.
  - İsteğe bağlı "Bu siteye her zaman güven" kutusu.
- **Sarı şerit:** Shadow DOM içinde, kapatılabilir.
- **Popup:** daemon durumu, açık sekmenin kararı ve gerekçeleri, istisna listesi.

## 8. Gizlilik özeti
- URL'ler daemon belleğinde kısa süre tutulur; diske ve varsayılan loga yazılmaz.
- Eklenti oturum verisini `storage.session`'da tutar. Kalıcı olan yalnızca istisna domainleridir.
- Form değerleri hiçbir koşulda saklanmaz ve gönderilmez.
- Tranco indirmesi yalnızca kurulumda ve kullanıcı onayıyla yapılır.

## 9. Test stratejisi
- **Rust (`cargo test`):**
  - her sinyal için birim testi,
  - `url_cases.json`,
  - Host/Origin koruması, fazladan alan reddi, gövde/URL sınırları,
  - çekirdekte ağ crate'i olmadığının `cargo tree` ile doğrulanması,
  - URL loglanmaması,
  - hız: analiz ortalaması < 2 ms (debug build'de < 2 ms; release'te çok daha hızlı).
- **WASM:** `wasm-pack test --node` ile birkaç örnekte yerel çekirdekle aynı karar.
- **TypeScript (Vitest + jsdom):** Luhn, TCKN, alan sınıflandırıcı, kalkan politikası, background akışı, arayüz.
- **Uçtan uca (elle):** `*.localhost` adresleri 127.0.0.1'e çözülür. `testdata/pages/` yerel olarak servis edilir ve README'deki kontrol listesiyle denenir.

## 10. Kararlar ve kalanlar
**Ahmet'in kararları:**
- Faz 0+1 kapsamı, eşikler, şifre alanı politikası.
- Rust çekirdek, imzalı tek yönlü güncelleme (Faz 2), küçük uzman modeller.
- Tüm kanallar, önce aile ve Android (ROADMAP).

**Tasarımcının kararları (düzeltilebilir):**
- Sinyal ağırlıkları, barındırma platformlarının allowlist dışı tutulması.
- Origin/Host koruması, engel ayrıntısının URL yerine storage'da taşınması.
- Eklentide Tranco 10K, loopback muafiyeti, marka sinyali önceliği.
- Yükleme sonrası BLOCK'un engel sayfasına gitmesi, çevrimdışı DOM skorlaması yok, geçiş izni kapsamı.
- DOM'a özgü kalkan kodunun TS'de kalması.

**Uygulayıcıya bırakılanlar:**
- Crate içi modül bölümlemesi ve Vite yapılandırması.
- TR allowlist ve markaların tam listesi (§6.3 kurallarına uyarak).
- Gerekçe metinlerinin üslubu.
