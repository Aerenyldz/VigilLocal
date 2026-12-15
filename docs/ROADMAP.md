# VigilLocal Yol Haritası

Güncelleme: 2026-12-15 · Kararlar: Ahmet (soru-cevap turu)

## Vizyon
VigilLocal, arka planda sürekli çalışan bir uygulama. Kullanıcı bir linke, mesaja veya QR koda dokunduğunda, kart, şifre veya kimlik bilgisi girmeden önce oltalamayı yakalıyor. Bunu yalnızca tarayıcıda değil, PC'de ve ileride telefonda her kanalda yapıyor. Tüm analiz cihazın kendisinde çalışıyor. Cihazdan dışarı hiçbir kullanıcı verisi (URL, mesaj, ekran) çıkmıyor.

## Temel kararlar
| Konu | Karar | Neden |
|---|---|---|
| Analiz çekirdeği | **Rust** (`vigil-core`): kurallar, skor, ileride model çağrısı | Tek kod; PC programı, tarayıcı eklentisi (WebAssembly), Android ve iOS aynı çekirdeği kullanır. Az bellek tüketir, telefonun arka plan sınırlarına sığar |
| Python | Yalnızca model eğitimi ve geliştirici araçları | Çalışma anında Python yok, kurulumu basit |
| Kanallar | Tarayıcı, uygulamadan tıklanan linkler, tüm uygulama bağlantıları (domain düzeyi), mesaj metinleri, QR/ekran | Ahmet'in seçimi: hepsi |
| Kitle | Önce Ahmet ve ailesi, sonra ürün. **Android önce**, iOS sonra | iOS çok daha kapalı |
| Güncelleme | **İmzalı, tek yönlü** günlük kural/model paketi | Yeni sahte siteler her gün çıkıyor. İçeri yalnızca indirme yapılır, dışarı veri çıkmaz |
| Yapay zekâ | **Küçük uzman modeller**, yerelde çalışır (ONNX Runtime) | Hızlı (1–40 ms), telefonda da sığıyor. Sohbet eden bir LLM yok |
| Eğitim verisi | Açık listeler (USOM, PhishTank, OpenPhish, URLHaus) + sentetik Türkçe örnekler. Ahmet'in kendi yaşadığı vaka, kişisel bilgileri silinerek ilk gerçek test örneği olur | Gerçek veri sonra birlikte toplanacak |

## Fazlar
Sıra, kullanıcıyı en erken nereden koruyabileceğimize göre belirlendi.

**Faz 0: İskelet ve sözleşmeler** *(şimdi)*
Rust çalışma alanı, brand-vault verileri, API sözleşmesi, öznitelik sözlüğü, tehdit modeli.

**Faz 1: Çekirdek kural motoru + tarayıcı koruması (ilk MVP)** *(şimdi)*
- `vigil-core`: URL ve marka taklidi kuralları, skor, gerekçeler.
- `vigil-daemon`: yerel servis, yalnızca 127.0.0.1.
- Chrome/Edge eklentisi: aynı çekirdeği WebAssembly olarak çalıştırır (çevrimdışı mod). Ayrıca canlı form kalkanı ve kırmızı/sarı uyarılar.

**Faz 2: PC arka plan uygulaması + harici linkler + güncelleme**
- Görev çubuğunda simge ve oturum açılınca otomatik başlama. Windows bildirimleriyle uyarı.
- Link yakalayıcı (win-router): WhatsApp, Telegram ve e-postadan tıklanan link tarayıcıdan önce taranır.
- İmzalı tek yönlü güncelleme kanalı (ed25519 imzası, sürüm kontrolü, bozuk paket reddi).
- Ekrandaki QR kodu tarama (kısayol tuşuyla).

**Faz 3: İzole sandbox ve sayfa röntgeni**
- Bilgisayarda zaten kurulu Edge/Chromium, Rust'tan uzaktan kumandayla (CDP) çerezsiz ve geçici profille açılır.
- Yönlendirme zinciri çözülür, gizli ödeme formları aranır, ekran görüntüsü yalnızca bellekte tutulur.
- Yerel ağa erişim engeli (SSRF koruması), indirme yok, ≤3000 ms.

**Faz 4: Yerel yapay zekâ v1**
- Eğitim hattı (Python, `training/`): açık veriler ve sentetik Türkçe örneklerle URL+DOM puanlayıcı (LightGBM → ONNX, ~1 MB).
- Görsel marka benzerliği: pHash + küçük görsel kodlayıcı (INT8, ~10 MB). 30 kurumluk marka kasası.
- Çekirdek modelleri `ort` (Rust ONNX Runtime) ile çalıştırır. Öznitelik sözlüğü değişirse kurallara düşen gölge mod devreye girer.

**Faz 5: Tüm uygulama bağlantıları (PC) + mesaj metinleri (PC)**
- Yerel DNS filtresi: her uygulamanın gittiği domain çekirdekten geçer. Yalnızca domain görülür, sayfa içeriği görülmez.
- Windows bildirim dinleyicisi (kullanıcı izniyle): WhatsApp/Telegram bildirim metinleri Türkçe dolandırıcılık metin modeliyle puanlanır (~30 MB, INT8).

**Faz 6: Android uygulaması**
- Kotlin uygulaması, `vigil-core`'u uniffi köprüsüyle kullanır.
- Kanallar: varsayılan tarayıcı köprüsü (link yakalama), yerel VpnService DNS filtresi (uzak sunucu yok), bildirim dinleyicisi (SMS/WhatsApp metni), QR tarayıcı.
- Önce ailede kullanım. Play Store izin kuralları Faz 8'de.

**Faz 7: iOS (izin verilen ölçüde)**
- Safari web eklentisi (Faz 1 eklentisinin yeniden kullanımı) ve SMS filtre eklentisi (bilinmeyen gönderenler).
- Tüm uygulama DNS filtresi iOS'ta kısıtlı; ayrıca araştırılacak.

**Faz 8: Ürünleşme**
Kurulum paketi ve kod imzalama, Play Store/App Store politikaları, gizlilik politikası, çökme raporu olmadan hata geri bildirimi.

## Araştırma parkı (şimdilik yapılmayacaklar)
- **JEPA (I-JEPA / V-JEPA):** Etiketsiz veriden öğrenme yöntemi.
  - V-JEPA video için tasarlandı, oltalama problemine uymuyor.
  - Taramada oltalama veya cihaz üstü Türkçe metin için hazır küçük bir JEPA modeli bulunmadı. Metin tarafında JEPA henüz araştırma aşamasında.
  - İleride işe yarayabileceği tek yer: elimizde çok sayıda etiketsiz sayfa ekran görüntüsü birikirse, görsel kodlayıcıyı JEPA tarzı ön eğitimle güçlendirmek.
  - Faz 4 sonrasında, veri birikince yeniden değerlendirilecek.
- **Yerel LLM ile açıklama:** PC'de ~1–2 GB'lık bir model. Şimdilik seçilmedi; gri bölge vakaları için ileride değerlendirilebilir.
