<div align="center">
  <img src="crates/vigil-app/icons/icon.png" alt="VigilLocal Muhafız Kedi Logosu" width="104" />
  <h1>VigilLocal</h1>
  <p><strong>Türkiye odaklı, %100 cihaz içinde çalışan oltalama (phishing) ve sahte ödeme sayfası kalkanı.</strong></p>
  <p><em>Hiçbir URL, sayfa içeriği, pano metni, dosya veya form girdisi cihazdan dışarı çıkmaz.</em></p>
</div>

---

## Neden VigilLocal?

Türkiye'de oltalama saldırıları çoğu zaman e-Devlet, PTT/HGS, İSPARK, İBB, İSKİ, İGDAŞ, kargo firmaları ve bankaların taklit edilmesiyle yayılıyor. Üstelik bazı sahte siteler adres çubuğunda hiçbir ipucu vermeden (`zuck.cc` gibi alakasız alan adlarında) ilk adımda yalnızca plaka veya telefon numarası sorup kart bilgisini ikinci adımda istiyor.

**VigilLocal**, tek bir kural çekirdeğini (**Rust**) hem masaüstü uygulamasında hem de tarayıcı eklentisinde (**WebAssembly**) çalıştırarak kullanıcıyı daha bilgi girmeden önce yakalar ve engeller.

## Koruma Katmanları

| Katman | Ne Yapar? | Nasıl Korur? |
|---|---|---|
| **Tarayıcı Gezinme Kalkanı** | Chrome/Edge eklentisi açılan adresleri analiz eder | Taklit marka, sahte `.gov.tr`, riskli uzantılar ve tuzak kelimeleri engeller |
| **Canlı Form ve Sayfa Kalkanı** | Sayfadaki marka, tuzak metin ve form alanlarını inceler | Kart, CVV, T.C. kimlik, SMS kodu, şifre ve sahte kurum formlarına geçit vermez |
| **Çevrimdışı Çekirdek (WASM)** | Masaüstü uygulaması kapalıyken bile çalışır | Eklenti içindeki Rust→WASM çekirdeğiyle korumayı kesintisiz sürdürür |
| **Kalkan Tüneli (Yerel DNS)** | Bilgisayardaki tüm uygulamaların DNS isteklerini süzer | WhatsApp, Telegram, oyun veya e-posta fark etmeksizin sahte site bağlantısını keser |
| **Pano ve Dosya Kalkanı** | Kopyalanan linkleri/IBAN'ları ve İndirilenler'i izler | Pano korsanını (IBAN/kripto değişimi) ve `fatura.pdf.exe` gibi tuzak dosyaları yakalar |

---

## Hızlı Kurulum (Windows Masaüstü + Eklenti)

### 1. Masaüstü Uygulaması (Önerilen)

Gereksinimler: [Rust](https://www.rust-lang.org/tools/install), [wasm-pack](https://rustwasm.github.io/wasm-pack/), [Node.js](https://nodejs.org/) (20+), Python 3.11+ (yalnızca yardımcı betikler için).

```powershell
cargo build --release -p vigil-app
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\install-windows.ps1
```

Kurulum betiği:
- `VigilLocal.exe` dosyasını `%LOCALAPPDATA%\Programs\VigilLocal` klasörüne kopyalar,
- Başlat menüsüne kısayol ekler ve oturum açılınca tepside sessizce başlatır,
- Durumu kontrol etmek için `.\tools\check-install.ps1`, kaldırmak için `-Uninstall` parametresi kullanılabilir.

> **Kalkan Tüneli (İsteğe Bağlı):** Uygulama içinde **Kalkanlar → Kalkan tüneli → Aç** yolunu izleyerek sistem genelinde DNS korumasını açabilirsin (bir kez yönetici izni ister). VigilLocal yanıt vermezse bekçi görev yönlendirmeyi 1 dakika içinde otomatik kaldırır; internetin kesilmez. Durum kontrolü için: `.\tools\check-tunnel.ps1`.

### 2. Chrome / Edge Eklentisi

```powershell
cd extension
npm install
npm run build
```

1. Tarayıcıda `chrome://extensions` (Edge için `edge://extensions`) adresini aç.
2. Sağ üstten **Geliştirici modu**nu aç.
3. **Paketlenmemiş öğe yükle** butonuna basıp `extension/dist` klasörünü seç.
4. Eklenti, `extension/dist` yeniden derlendiğinde 30 saniye içinde kendini otomatik yeniler.

### İsteğe Bağlı: Popüler Site Listesi (Tranco)

Bilinen popüler sitelerin daha hızlı güvenli sayılması için tek seferlik liste indirebilirsin (çalışma anında ağa çıkılmaz):

```powershell
py -3.11 tools/fetch_tranco.py
cd extension; npm run build
```

---

## Proje Yapısı

| Klasör | İçerik |
|---|---|
| `crates/vigil-core` | Sıfır ağ bağımlılıklı analiz çekirdeği (URL, DOM, dosya, pano kuralları ve skor motoru) |
| `crates/vigil-daemon` | Yalnızca `127.0.0.1:8765` üzerinde çalışan yerel HTTP servisi ve DNS kalkanı |
| `crates/vigil-wasm` | Eklenti için WebAssembly derleme hedefi |
| `crates/vigil-app` | Tauri tabanlı masaüstü arayüzü, tepsi simgesi, köşe uyarı pop-up'ı ve izleyiciler |
| `extension/` | Manifest V3 Chrome/Edge eklentisi (koyu yeşil bekçi kedi arayüzü + içerik kalkanı) |
| `brand-vault/` | Kurum/banka listeleri, güvenilir domainler, riskli uzantılar ve Türkçe gerekçe metinleri |
| `docs/` | [Mimari](docs/ARCHITECTURE.md) · [API](docs/API.md) · [Tehdit Modeli](docs/THREAT_MODEL.md) · [Yol Haritası](docs/ROADMAP.md) |

---

## Geliştirici Testleri

```powershell
# Rust çalışma alanı testleri
cargo test --workspace

# WebAssembly çekirdek testleri
wasm-pack test --node crates/vigil-wasm

# Eklenti testleri ve tip kontrolü
cd extension
npm test
npx tsc --noEmit

# Python yardımcı testleri
cd ..\tools
py -3.11 -m unittest test_fetch_tranco
```

### Yerel Test Sayfalarıyla Elle Deneme

```powershell
py -3.11 -m http.server 8000 --bind 127.0.0.1 --directory testdata/pages
```

| # | Test Adresi | Beklenen Sonuç |
|---|---|---|
| 1 | `http://hgs.ptt.gov.tr.odeme-panel.localhost:8000/fake_hgs.html` | Kırmızı engel sayfası (hem motor açıkken hem kapalıyken) |
| 2 | `http://ziraat-giris.localhost:8000/fake_bank_login.html` | Sarı uyarı şeridi → analiz bitince engel sayfası / form kalkanı |
| 3 | `http://kucukforum.localhost:8000/plain_forum_login.html` | Motor açıkken `http` uyarısı; şifre alanında kalkan çıkmaz |
| 4 | `http://kucukdukkan.localhost:8000/card_shop.html` | Kart alanında kırmızı form kalkanı |
| 5 | `http://kucukdukkan.localhost:8000/late_card_field.html` | 2 sn sonra eklenen kart alanında kalkan |

---

## Gizlilik Sözü

- **Veri çıkışı yok:** Ziyaret edilen adresler, sayfa metinleri, kopyalanan yazılar ve indirilen dosya adları hiçbir sunucuya gönderilmez.
- **Hassas girdi saklanmaz:** Kart numarası, T.C. kimlik, şifre ve SMS kodları yalnızca tarayıcı içinde anlık desen kontrolünden geçer; diske veya günlüğe yazılmaz.
- **Oturum belleği:** Olay geçmişi yalnızca uygulama açıkken bellekte tutulur.

## Katkıda Bulunma ve Lisans

Türkiye'de sık taklit edilen yeni kurum/marka önerilerini veya sahte alan adı kalıplarını `brand-vault/` altına Issue / Pull Request olarak ekleyebilirsin.

Bu proje [MIT Lisansı](LICENSE) ile açık kaynak olarak sunulmaktadır.
