# VigilLocal

Türkiye odaklı, %100 yerel çalışan oltalama (phishing) ve sahte ödeme sayfası koruması.
Hiçbir URL, sayfa içeriği veya kullanıcı girdisi cihazdan dışarı çıkmaz.

- Yol haritası: [docs/ROADMAP.md](docs/ROADMAP.md)
- Mimari: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) · API: [docs/API.md](docs/API.md) · Tehdit modeli: [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md)
- Faz 0+1 tasarımı: [docs/superpowers/specs/2026-12-15-vigillocal-faz0-1-design.md](docs/superpowers/specs/2026-12-15-vigillocal-faz0-1-design.md)

## Parçalar
| Klasör | Ne yapar? |
|---|---|
| `crates/vigil-core` | Analiz çekirdeği (Rust). Kurallar, skor ve gerekçeler burada. Ağa erişimi yok. |
| `crates/vigil-daemon` | Bilgisayarda çalışan yerel motor. Yalnızca `127.0.0.1:8765` adresini dinler. |
| `crates/vigil-wasm` | Aynı çekirdeğin tarayıcı sürümü. Motor kapalıyken eklenti bunu kullanır. |
| `extension/` | Chrome/Edge eklentisi: gezinme kontrolü, engel sayfası, sarı uyarı şeridi ve canlı form kalkanı. |
| `brand-vault/` | Resmi kurum/banka domainleri, markalar ve Türkçe gerekçe metinleri. |

## Masaüstü uygulaması (önerilen)
VigilLocal artık terminal açmadan, normal bir uygulama gibi çalışır. Yerel motor uygulamanın içindedir.
- Pencereyi kapatınca uygulama saatin yanındaki tepsiye iner ve korumaya devam eder. Tamamen kapatmak için tepsi simgesine sağ tıklayıp "Çıkış"ı seç.
- Tehdit engellendiğinde ekranın sağ alt köşesinde kedi maskotlu bir uyarı çıkar. Ana pencere ve tepsi simgesi 2 dakika boyunca kırmızıya döner.
- "Bilgisayar açılınca otomatik başlat" ayarı uygulamanın içindeki anahtardan açılır. Varsayılan olarak kapalıdır.

```powershell
cargo build --release -p vigil-app
```
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\install-windows.ps1
```
Kurulum programı `%LOCALAPPDATA%\Programs\VigilLocal`'a kopyalar, Başlat menüsüne kısayol koyar ve oturum açılınca otomatik başlatır. Durumu görmek için `tools\check-install.ps1`, kaldırmak için aynı kurulum komutuna `-Uninstall` ekle.

**Kalkan tüneli (isteğe bağlı, önerilir):** Uygulamada *Kalkanlar → Kalkan tüneli → Aç* (bir kez yönetici izni ister). Bilgisayardaki her programın bağlanmak istediği site adını kontrol eder; eklenti olmasa bile sahte sitelere bağlantı kurdurmaz. Dakikada bir çalışan bekçi görev, VigilLocal yanıt vermezse yönlendirmeyi kaldırır, internet kesilmez. Durumu görmek için: `tools\check-tunnel.ps1`.

**Neyi kapsar?**
- **Tarayıcıda açılan her link:** eklenti yüklüyse. WhatsApp, Telegram, Discord ya da e-postada tıklanan linkler varsayılan tarayıcıda açıldığı için bunlar da kapsanır.
- **Herhangi bir uygulamada kopyalanan link:** SMS, mesaj veya e-posta metnindeki link kopyalandığı anda kontrol edilir (pano kalkanı).
- **Sahte ödeme ve giriş formları:** kart, T.C. kimlik, SMS kodu ve şifre alanlarında canlı kalkan devreye girer.
- **Tüm programların bağlantıları (kalkan tüneli):** tarayıcı, WhatsApp, oyun, e-posta fark etmez; site adı sahteyse bağlantı kurulmaz.
- **Pano korsanı:** kopyalanan IBAN veya kripto adresi bir zararlı yazılım tarafından fark ettirmeden değiştirilirse uyarır.
- **Tehlikeli indirmeler:** İndirilenler klasörüne gelen `fatura.pdf.exe` gibi belge kılığındaki programlar.
Çalıştırılacak dosya: `target\release\VigilLocal.exe`. Popüler site listesini (Tranco) uygulamada kullanmak için `brand-vault/tranco/tranco_top100k.txt` dosyasını `%LOCALAPPDATA%\com.vigillocal.app\` klasörüne kopyala. Uygulama bu listeyi güvenlik nedeniyle yalnızca kendi klasöründen okur. Kurulum paketi (installer) daha sonra eklenecek.

## Kurulum (geliştirici)
Gerekenler: Rust (stable), `wasm-pack`, Node 24, Python 3.11 (yalnızca araçlar için).

```powershell
cargo build --release -p vigil-daemon
```
```powershell
cd extension; npm install; npm run build
```

## Çalıştırma
1. Yerel motoru başlat (repo kökünden):
   ```powershell
   cargo run --release -p vigil-daemon
   ```
2. Chrome veya Edge'de `chrome://extensions` (Edge: `edge://extensions`) sayfasını aç. **Geliştirici modu**nu aç, **Paketlenmemiş öğe yükle** ile `extension/dist` klasörünü seç.
3. İsteğe bağlı: eklenti ID'sini motora sabitle (yalnızca bu eklenti erişebilsin):
   ```powershell
   $env:VIGIL_ALLOWED_EXTENSION_IDS = "<eklenti-id>"; cargo run --release -p vigil-daemon
   ```

### İsteğe bağlı: Tranco popüler site listesi
Popüler sitelerin daha hızlı "güvenli" sayılması için **tek seferlik** indirme yapılır (tranco-list.eu). Liste yalnızca `brand-vault/tranco/` altına yazılır; çalışma anında ağa çıkılmaz.
```powershell
py -3.11 tools/fetch_tranco.py
```
Ardından eklentiyi yeniden derle (`npm run build`) ve motoru yeniden başlat.

## Testler
```powershell
cargo test --workspace
```
```powershell
wasm-pack test --node crates/vigil-wasm
```
```powershell
cd extension; npm test; npx tsc --noEmit
```
```powershell
cd tools; py -3.11 -m unittest test_fetch_tranco
```

## Uçtan uca deneme (elle)
Chrome, `*.localhost` ile biten her adresi bu bilgisayara yönlendirir. Sahte sayfaları yerelde aç:
```powershell
py -3.11 -m http.server 8000 --bind 127.0.0.1 --directory testdata/pages
```

Not: Test sayfaları `http` ile açılır. Motor açıkken hassas form içeren sayfalar "şifreli olmayan bağlantıda hassas form" sinyali de alır, bu yüzden bazıları doğrudan engellenir. Form kalkanını tek başına görmek için 4. ve 5. satırları **motor kapalıyken** dene.

| # | Adres | Motor açık | Motor kapalı |
|---|---|---|---|
| 1 | `http://hgs.ptt.gov.tr.odeme-panel.localhost:8000/fake_hgs.html` | Kırmızı engel sayfası | Kırmızı engel sayfası (çevrimdışı çekirdek) |
| 2 | `http://ziraat-giris.localhost:8000/fake_bank_login.html` | Önce sarı şerit; sayfa analizi bitince (<1 sn) engel sayfası. Daha önce T.C. kimlik alanına tıklanırsa kırmızı kalkan | Sarı şerit; T.C. kimlik veya şifre alanında kırmızı kalkan |
| 3 | `http://kucukforum.localhost:8000/plain_forum_login.html` | Sarı şerit (şifre, şifresiz bağlantıda); şifre alanında kalkan **yok**; "Giriş" kilitli | Hiçbir uyarı yok |
| 4 | `http://kucukdukkan.localhost:8000/card_shop.html` | Engel sayfası (http üzerinde kart formu) | Kart alanında kırmızı kalkan; "devam et" sonrası aynı sekmede 30 dk sessiz |
| 5 | `http://kucukdukkan.localhost:8000/late_card_field.html` | 2 sn sonra alan gelince engel sayfası | 2 sn sonra gelen kart alanında kırmızı kalkan |
| 6 | Motoru kapat, 1 dk bekle | Rozet "OFF" | — |
