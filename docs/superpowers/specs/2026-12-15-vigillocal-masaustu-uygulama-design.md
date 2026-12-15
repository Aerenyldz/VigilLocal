# VigilLocal Masaüstü Uygulaması: Tasarım Notu (Faz 2'nin ilk dilimi)

Tarih: 2026-12-15 · Durum: Ahmet "mantığı kur, görsel tasarım Gemini'den gelecek" dedi. Kısa tasarım; görsel kabuk sonra giydirilecek.

## Amaç
VigilLocal'ın terminal (cmd) açmadan, normal bir uygulama gibi arka planda çalışması:
- Bir kez açılır, pencere kapatılınca tepsiye (saatin yanı) iner, çalışmaya devam eder.
- İsteğe bağlı olarak oturum açılınca kendiliğinden başlar.
- Tehdit engellendiğinde ekranın köşesinde maskotlu bir pop-up çıkar; tepsi simgesi ve ana pencere otomatik olarak kırmızıya döner.
- Güvendeyken koyu yeşil tema ve mavi maskot, tehditte kırmızı. Motor çalışmıyorsa gri.

## Yaklaşım
| Seçenek | Karar |
|---|---|
| **Tauri 2** (Rust + sistemin WebView2'si) | **Seçildi.** Çekirdek zaten Rust; yerel motor aynı süreçte çalışır. Uygulama küçük (~10 MB) ve az bellek kullanır. Arayüz HTML/CSS olduğu için Gemini tasarımı kolayca giydirilir. |
| Electron | Reddedildi: 100+ MB, yüksek bellek, ikinci bir çalışma zamanı (Node). |
| Saf Windows servisi + ayrı arayüz | Reddedildi: servis kullanıcı masaüstüne pop-up çıkaramaz, iki süreç yönetmek gerekir. |

## Bileşenler
1. **Motor olayları (`vigil-daemon`):** `/v1/check/url` veya `/v1/check/dom` sonucu BLOCK ya da WARN olduğunda bir `ThreatEvent` yayınlanır (`tokio::sync::broadcast`). Olayın içeriği:
   - zaman, host, kayıtlı domain, karar, skor, gerekçeler, kaynak (`url` | `dom`)
   - **tam URL yok** (yol ve parametreler kişisel veri taşıyabilir)
2. **Koruma durumu (`vigil-daemon::protection`, saf Rust, test edilebilir):**
   - Modlar: `Safe` | `Threat` | `EngineDown`.
   - Bir BLOCK olayından sonra **2 dakika** `Threat` modunda kalınır; kullanıcı "Tamam" derse hemen `Safe`'e dönülür.
   - WARN olayları listeye eklenir ama modu değiştirmez ve pop-up çıkarmaz (alarm yorgunluğuna karşı).
   - Aynı domain için **60 saniye** içinde ikinci pop-up çıkmaz.
   - Bellekte en fazla 50 olay tutulur; sayaçlar: bugün kontrol edilen link sayısı ve engellenen site sayısı.
   - Hiçbir şey diske yazılmaz (gizlilik).
3. **Masaüstü uygulaması (`crates/vigil-app`, Tauri 2):**
   - Yerel motoru aynı süreçte `127.0.0.1:8765` üzerinde başlatır. Port doluysa durum `EngineDown` olur ve arayüzde açıklama gösterilir.
   - Tepsi simgesi üç renkte (mavi, kırmızı, gri), kodla çizilir; maskot tasarımı gelince değiştirilecek. Tepsi menüsü: "VigilLocal'ı aç", "Çıkış".
   - Ana pencere: kapatma tuşu uygulamayı kapatmaz, tepsiye gizler. Tek kopya çalışır; ikinci açılış mevcut pencereyi öne getirir.
   - Pop-up penceresi: çerçevesiz, her zaman üstte, görev çubuğunda görünmez. Sağ alt köşede açılır ve 8 sn sonra kapanır. Tıklanınca ana pencereyi açar.
   - Otomatik başlama: arayüzdeki anahtarla açılır/kapanır. **Varsayılan kapalı** (kullanıcının açık izni olmadan sistemde kayıt anahtarı yazılmaz).
   - Release derlemesinde konsol penceresi açılmaz (`windows_subsystem = "windows"`).
4. **Geçici arayüz (`crates/vigil-app/ui/`):**
   - Derleme adımı olmayan HTML/CSS/JS, `window.__TAURI__` ile çalışır.
   - Renkler CSS değişkenlerinde; `body[data-mode]` değerine göre (güvende / tehdit / kapalı) değişir.
   - Gemini tasarımı geldiğinde yalnızca bu klasör değişecek.

## Hedef olmayanlar (bu dilim)
Kurulum paketi (MSI/NSIS) ve imzalama, link yakalayıcı (win-router), imzalı güncelleme, QR tarama, final logo ve maskot.

## Test
- **Olay yayını ve durum makinesi:** `cargo test` ile birim testleri.
- **Tauri kabuğu:** derleme ve kısa bir duman çalıştırması. Uygulama açılır, `/health` cevap verir, ardından yalnızca başlattığımız süreç kapatılır.
- **Pencere, tepsi ve pop-up:** görsel olarak Ahmet dener.
